import fs from "node:fs";
import path from "node:path";
import {
  canonicalRegularFile,
  fileSha256,
} from "katana-render-validation/native-build/file-records";
import { z } from "zod";
import { RuntimeFragmentFactory, type RuntimeFragment } from "./runtime_bundle";

const provenanceSchema = z.strictObject({
  sourceCommit: z.string().regex(/^[a-f0-9]{40}$/u),
  sourceInventory: z.string().min(1),
  fragments: z.array(
    z.strictObject({
      path: z.string().regex(/^[a-z0-9_]+\.js$/u),
      source: z.string().min(1),
      sourceSha256: z.string().regex(/^[a-f0-9]{64}$/u).optional(),
      sha256: z.string().regex(/^[a-f0-9]{64}$/u),
    }),
  ).length(27),
});

export function sharedDomBundleFragments(ownerRoot: string): RuntimeFragment[] {
  if (!path.isAbsolute(ownerRoot) || fs.realpathSync(ownerRoot) !== ownerRoot) {
    throw new Error("shared DOM owner root must be canonical");
  }
  const domRoot = path.resolve(import.meta.dir, "../dom");
  const provenance = canonicalRegularFile(path.join(domRoot, "provenance.json"), "shared DOM provenance");
  const { fragments } = provenanceSchema.parse(JSON.parse(fs.readFileSync(provenance, "utf8")));
  if (new Set(fragments.map((fragment) => fragment.path)).size !== fragments.length) {
    throw new Error("shared DOM fragment inventory is duplicated");
  }

  return fragments.map(({ path: name, sha256 }) => {
    const physical = canonicalRegularFile(path.join(domRoot, name), "shared DOM input");
    const relative = path.relative(ownerRoot, physical).split(path.sep).join("/");
    if (
      !relative || relative === ".." || relative.startsWith("../") ||
      path.posix.isAbsolute(relative) || path.win32.isAbsolute(relative) ||
      fileSha256(physical) !== sha256
    ) {
      throw new Error(`shared DOM fragment identity differs: ${name}`);
    }
    return RuntimeFragmentFactory.verbatim(name.replaceAll("_", "-"), relative);
  });
}
