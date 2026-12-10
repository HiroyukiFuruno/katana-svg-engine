import { z } from "zod";
import type { RuntimeBundleDefinition } from "./runtime_bundle";

export type RuntimeBundleMode = "write" | "check";

export interface ClassicGenerationSource {
  readonly code: string;
  readonly sha256: string;
}
export interface ClassicGenerationMappedSource extends ClassicGenerationSource {
  readonly map: string;
}
export interface ClassicRollupGeneration {
  readonly name: string;
  readonly normalizedProvenance: string;
  readonly normalized: ClassicGenerationSource;
  readonly inner: ClassicGenerationMappedSource;
  readonly wrapper: ClassicGenerationSource;
  readonly rollup: ClassicGenerationMappedSource;
  readonly final: ClassicGenerationMappedSource;
}
export interface ClassicGenerationEvidence {
  readonly generation: ClassicRollupGeneration;
  readonly header: string;
  readonly contentSha256: string;
  readonly physicalMap: string;
  readonly inputPins?: string | undefined;
}
export type ClassicGenerationObserver = (generation: ClassicRollupGeneration) => void;

export interface GeneratedBundle {
  readonly definition: RuntimeBundleDefinition;
  readonly outputPath: string;
  readonly content: string;
  readonly checksum: string;
  readonly classicGeneration?: ClassicGenerationEvidence;
}

const sourceSchema = z
  .object({ code: z.string(), sha256: z.string().regex(/^[a-f0-9]{64}$/) })
  .strict();
const mappedSchema = sourceSchema.extend({ map: z.string() }).strict();
export const classicRollupGenerationSchema = z
  .object({
    name: z.enum(["mermaid", "drawio", "zenuml"]),
    normalizedProvenance: z.string(),
    normalized: sourceSchema,
    inner: mappedSchema,
    wrapper: sourceSchema,
    rollup: mappedSchema,
    final: mappedSchema,
  })
  .strict();
export const classicGenerationEvidenceSchema = z
  .object({
    generation: classicRollupGenerationSchema,
    header: z.string(),
    contentSha256: z.string(),
    physicalMap: z.string(),
    inputPins: z.string().optional(),
  })
  .strict();

export const classicCompletedGenerationEvidenceSchema = classicGenerationEvidenceSchema
  .extend({ inputPins: z.string().min(1) })
  .strict();
