import { expect, test } from "bun:test";
import { createHash } from "node:crypto";
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { sharedDomBundleFragments } from "./bundle/shared-dom-fragments";
import provenance from "./dom/provenance.json";

test("the package exports the full pinned DOM fragment inventory", () => {
  expect(provenance.fragments).toHaveLength(27);
  expect(new Set(provenance.fragments.map(({ path }) => path)).size).toBe(27);
  for (const fragment of provenance.fragments) {
    const file = fileURLToPath(import.meta.resolve(`katana-diagram-bridge-scripts/dom/${fragment.path}`));
    expect(createHash("sha256").update(fs.readFileSync(file)).digest("hex")).toBe(fragment.sha256);
  }
});

test("bundle fragments retain the verified DOM order and owner-relative source paths", () => {
  const root = path.resolve(import.meta.dir, "..");
  const actual = sharedDomBundleFragments(root);
  expect(actual.map(({ sourcePath }) => sourcePath)).toEqual(
    provenance.fragments.map(({ path: name }) => `scripts/dom/${name}`),
  );
  expect(actual[0]?.label).toBe("browser-globals.js");
  expect(actual.at(-1)?.label).toBe("dom-text-measure.js");
  expect(() => sharedDomBundleFragments(path.join(import.meta.dir, "bundle"))).toThrow(
    "fragment identity differs",
  );
});
