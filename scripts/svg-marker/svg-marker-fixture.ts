import fs from "node:fs";
import path from "node:path";
import { z } from "zod";
const WIDTH = 300;
const VIEWPORT_HEIGHT = 300;
const ORIGIN = "http://krr-marker.invalid";
const sha = z.string().regex(/^[a-f0-9]{64}$/);
const item = z.strictObject({
  input: z.string(),
  inputSha256: sha,
  upstreamPngSha256: sha,
  requestedWidth: z.literal(WIDTH),
  requestedHeight: z.number().int().positive().max(VIEWPORT_HEIGHT),
});
const inventory = z.strictObject({
  schema: z.literal("krr-svg-marker-capture-cases-v1"),
  requestedWidth: z.literal(WIDTH),
  cases: z.array(item).length(48),
});
type CaptureCase = z.infer<typeof item>;
type Pin = { path: string; sha256: string };
const hash = (data: Uint8Array) => createHash("sha256").update(data).digest("hex");

export function fixturePath(root: string, relative: string): string {
  if (
    !relative ||
    path.isAbsolute(relative) ||
    relative.includes("\\") ||
    relative.split("/").some((part) => !part || part === "." || part === "..")
  ) {
    throw new Error("invalid fixture path");
  }
  const file = path.resolve(root, relative);
  if (
    !file.startsWith(`${root}${path.sep}`) ||
    fs.realpathSync(file) !== file ||
    !fs.statSync(file).isFile()
  ) {
    throw new Error("fixture path escapes root or is not a regular file");
  }
  return file;
}

export function parseMarkerInventory(value: unknown): z.infer<typeof inventory> {
  const parsed = inventory.parse(value);
  const names = parsed.cases.map((entry) => entry.input);
  if (
    new Set(names).size !== names.length ||
    names.some((name) => !name.startsWith("tests/painting/") || !name.endsWith(".svg"))
  ) {
    throw new Error("invalid marker capture inventory paths");
  }
  if (
    parsed.cases.some(
      (entry) =>
        entry.requestedHeight !==
        (entry.input === "tests/painting/marker/percent-values.svg" ? 150 : 300),
    ) ||
    !names.includes("tests/painting/marker/percent-values.svg")
  ) {
    throw new Error("invalid marker capture inventory dimensions");
  }
  return parsed;
}
