import { createHash } from "node:crypto";
import { z } from "zod";
import type {
  RuntimeDefinitionProvenance,
  RuntimeFragmentInput,
} from "./runtime-source-provenance";
import { Lines, type Link, mapIndex, sourceMapSchema } from "./runtime-unused-source-map";

export const unusedDiagnosticSchema = z.object({
  severity: z.enum(["warning", "error", "information"]),
  category: z.string(),
  message: z.string(),
  location: z.object({
    path: z.string(),
    start: z.object({ line: z.number().int().positive(), column: z.number().int().positive() }),
    end: z.object({ line: z.number().int().positive(), column: z.number().int().positive() }),
  }),
});
export type UnusedDiagnostic = z.infer<typeof unusedDiagnosticSchema>;
export type RawUnusedSource = Readonly<{ code: string; sha256: string }>;
export type UnusedStage = "normalized" | "assembled";
export interface UnusedRawOrigin {
  sourcePath: string;
  sourceSha256: string;
  occurrence: number;
  start: number;
  end: number;
}
interface NormalizedFrame {
  start: number;
  end: number;
  assembledStart: number;
}
interface Frame {
  input: RuntimeFragmentInput;
  start: number;
  end: number;
}

function transformedSource(input: RuntimeFragmentInput, raw: string): string {
  let end = 0;
  const parts: string[] = [];
  for (const removed of input.transformRemovals) {
    if (removed.start < end || removed.end < removed.start || removed.end > raw.length)
      throw new Error("invalid transform removal");
    parts.push(raw.slice(end, removed.start));
    end = removed.end;
  }
  parts.push(raw.slice(end));
  return parts.join("");
}

export class RuntimeUnusedOrigin {
  readonly assembled: string;
  private readonly assembly: Map<number, Link | null>;
  private readonly normalization: Map<number, Link | null>;
  private readonly frames: Frame[];
  private readonly normalizedFrames: NormalizedFrame[];
  private readonly assemblyOrigins: Map<number, Link & { occurrence: number }>;
  private readonly lines: Record<UnusedStage, Lines>;
  constructor(
    readonly provenance: RuntimeDefinitionProvenance,
    readonly raw: ReadonlyMap<string, RawUnusedSource>,
  ) {
    const normalization = sourceMapSchema.parse(JSON.parse(provenance.normalizationMap));
    if (
      normalization.sources.join("\0") !== "@runtime/assembled" ||
      normalization.sourcesContent.length !== 1
    )
      throw new Error("unknown normalization input");
    const assembled = normalization.sourcesContent[0];
    if (assembled === undefined) throw new Error("missing assembled input");
    this.assembled = assembled;
    this.lines = { normalized: new Lines(provenance.code), assembled: new Lines(assembled) };
    const sources = new Map([...raw].map(([name, source]) => [name, new Lines(source.code)]));
    sources.set(
      provenance.entrypoint.source,
      new Lines(
        assembled.slice(
          provenance.entrypoint.assembledRange.start,
          provenance.entrypoint.assembledRange.end,
        ),
      ),
    );
    this.assembly = mapIndex(
      sourceMapSchema.parse(JSON.parse(provenance.assemblyMap)),
      this.lines.assembled,
      sources,
    );
    this.normalization = mapIndex(
      normalization,
      this.lines.normalized,
      new Map([["@runtime/assembled", this.lines.assembled]]),
    );
    this.frames = this.inputFrames();
    this.normalizedFrames = this.normalizedInputFrames();
    this.assemblyOrigins = this.indexAssemblyOrigins();
  }
  private inputFrames(): Frame[] {
    const labels = this.provenance.generatedSpans.filter((span) => span.kind === "label");
    if (labels.length !== this.provenance.rawInputs.length) throw new Error("missing input frame");
    let previousEnd = 0;
    return this.provenance.rawInputs.map((input, index) => {
      const label = labels[index];
      const raw = this.raw.get(input.sourcePath);
      if (
        !label ||
        !raw ||
        input.occurrence !== index ||
        raw.sha256 !== input.sourceSha256 ||
        raw.code.length !== input.rawLength
      )
        throw new Error("missing/changed physical source");
      const prefix = `/* ${input.label} */\n`;
      if (this.assembled.slice(label.start, label.end) !== prefix)
        throw new Error("changed input label");
      const content = transformedSource(input, raw.code);
      const end = label.end + content.length;
      if (label.start < previousEnd || label.end < label.start)
        throw new Error("ambiguous input frames");
      previousEnd = end;
      if (this.assembled.slice(label.end, end) !== content)
        throw new Error("changed assembled input");
      return { input, start: label.end, end };
    });
  }
  private normalizedInputFrames(): NormalizedFrame[] {
    const frames: NormalizedFrame[] = [];
    const parts: string[] = [];
    let assembled = 0;
    let normalized = 0;
    for (const removed of [...this.provenance.duplicateRemovals].sort(
      (a, b) => a.start - b.start,
    )) {
      if (
        !Number.isInteger(removed.start) ||
        !Number.isInteger(removed.end) ||
        removed.start < assembled ||
        removed.end < removed.start ||
        removed.end > this.assembled.length
      )
        throw new Error("invalid normalization removal");
      const retained = this.assembled.slice(assembled, removed.start);
      frames.push({
        start: normalized,
        end: normalized + retained.length,
        assembledStart: assembled,
      });
      parts.push(retained, "\n");
      normalized += retained.length + 1;
      assembled = removed.end;
    }
    const retained = this.assembled.slice(assembled);
    frames.push({
      start: normalized,
      end: normalized + retained.length,
      assembledStart: assembled,
    });
    parts.push(retained);
    if (parts.join("") !== this.provenance.code)
      throw new Error("changed normalization code/ranges");
    return frames;
  }
  private indexAssemblyOrigins(): Map<number, Link & { occurrence: number }> {
    const result = new Map<number, Link & { occurrence: number }>();
    let frameIndex = 0;
    let generatedIndex = 0;
    const generated = [...this.provenance.generatedSpans].sort((a, b) => a.start - b.start);
    for (const [at, link] of this.assembly) {
      while (generated[generatedIndex] && at >= (generated[generatedIndex]?.end ?? 0))
        generatedIndex++;
      const span = generated[generatedIndex];
      if (span && at >= span.start && at < span.end) continue;
      while (this.frames[frameIndex] && at >= (this.frames[frameIndex]?.end ?? 0)) frameIndex++;
      const frame = this.frames[frameIndex];
      const point = this.retainedAssemblyPoint(at, link, frame);
      if (point) result.set(at, point);
    }
    return result;
  }
  private retainedAssemblyPoint(
    at: number,
    link: Link | null,
    frame: Frame | undefined,
  ): (Link & { occurrence: number }) | null {
    if (!frame || !link || at < frame.start || frame.input.sourcePath !== link.source) return null;
    if (
      frame.input.transformRemovals.some(
        (range) => link.offset >= range.start && link.offset < range.end,
      )
    )
      return null;
    let expectedRaw = at - frame.start;
    for (const removed of frame.input.transformRemovals)
      if (expectedRaw >= removed.start) expectedRaw += removed.end - removed.start;
    if (link.offset !== expectedRaw) return null;
    if (this.raw.get(link.source)?.code[link.offset] !== this.assembled[at]) return null;
    return { ...link, occurrence: frame.input.occurrence };
  }
  private point(offset: number, stage: UnusedStage): Link & { occurrence: number } {
    let assembled = offset;
    if (stage === "normalized") {
      const link = this.normalization.get(offset);
      if (link?.source !== "@runtime/assembled") throw new Error("unmapped normalization position");
      const frame = this.normalizedFrames.find((part) => offset >= part.start && offset < part.end);
      if (!frame || link.offset !== frame.assembledStart + offset - frame.start)
        throw new Error("changed/virtual normalization mapping");
      assembled = link.offset;
      if (
        this.provenance.duplicateRemovals.some(
          (range) => assembled >= range.start && assembled < range.end,
        )
      )
        throw new Error("normalizer removed/virtual replacement");
    }
    const point = this.assemblyOrigins.get(assembled);
    if (!point) throw new Error("generated/virtual/transformed-out/unmapped position");
    if (this.raw.get(point.source)?.code[point.offset] !== this.lines[stage].code[offset])
      throw new Error("map/raw character mismatch");
    return point;
  }
  resolve(diagnostic: UnusedDiagnostic, stage: UnusedStage): UnusedRawOrigin {
    return resolveUnusedSpan(
      this.lines[stage],
      diagnostic,
      (offset) => this.point(offset, stage),
      this.raw,
    );
  }

  coverage(stage: UnusedStage) {
    const flags = this.frames.map((frame) => new Uint8Array(frame.input.rawLength));
    const table = stage === "normalized" ? this.normalization : this.assembly;
    for (const offset of table.keys()) {
      try {
        const point = this.point(offset, stage);
        const selected = flags[point.occurrence];
        if (selected) selected[point.offset] = 1;
      } catch {
        /* 未帰属点はcoveredへ昇格せず残す。 */
      }
    }
    return this.frames.map((frame, index) => {
      const units = flags[index];
      if (!units) throw new Error("missing coverage frame");
      let mapped = 0;
      for (const unit of units) mapped += unit;
      return {
        occurrence: frame.input.occurrence,
        sourcePath: frame.input.sourcePath,
        sourceSha256: frame.input.sourceSha256,
        rawUtf16: units.length,
        mappedUtf16: mapped,
        uncoveredUtf16: units.length - mapped,
        transformOut: frame.input.transformRemovals,
      };
    });
  }
}

export function physicalUnusedSource(bytes: Uint8Array): RawUnusedSource {
  return {
    code: new TextDecoder("utf-8", { fatal: true, ignoreBOM: true }).decode(bytes),
    sha256: createHash("sha256").update(bytes).digest("hex"),
  };
}

function resolveUnusedSpan(
  lines: Lines,
  diagnostic: UnusedDiagnostic,
  point: (offset: number) => Link & { occurrence: number },
  raw: ReadonlyMap<string, RawUnusedSource>,
): UnusedRawOrigin {
  const start = lines.biome(diagnostic.location.start.line, diagnostic.location.start.column);
  const end = lines.biome(diagnostic.location.end.line, diagnostic.location.end.column);
  if (end <= start) throw new Error("invalid diagnostic span");
  const first = point(start);
  for (let offset = start; offset < end; offset++) {
    const current = point(offset);
    if (
      current.source !== first.source ||
      current.occurrence !== first.occurrence ||
      current.offset !== first.offset + offset - start
    )
      throw new Error("discontinuous/ambiguous diagnostic span");
  }
  const source = raw.get(first.source);
  if (!source) throw new Error("missing raw source");
  return {
    sourcePath: first.source,
    sourceSha256: source.sha256,
    occurrence: first.occurrence,
    start: first.offset,
    end: first.offset + end - start,
  };
}
