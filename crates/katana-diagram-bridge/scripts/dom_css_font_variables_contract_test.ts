import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import path from "node:path";
import { createContext, runInContext } from "node:vm";
import { createDomProbe, loadSharedDomRuntime } from "./dom-contract-runtime-test-adapter";
import { sharedDomBundleFragments } from "./bundle/shared-dom-fragments";
import { RuntimeFragmentLoader } from "./bundle/runtime-fragment-loader";
import { RuntimeBundleDefinition } from "./bundle/runtime_bundle";

const OWNER_ROOT = path.resolve(import.meta.dir, "..");
const rawRuntime = new RuntimeFragmentLoader(OWNER_ROOT).loadDefinition(
  new RuntimeBundleDefinition("mermaid", "dom-contract-mermaid.js", sharedDomBundleFragments(OWNER_ROOT), ""),
);

const probe = createDomProbe(await loadSharedDomRuntime("mermaid"));

const independentCases: [string, string, string, string][] = [
  [
    "invalid-custom-var-grammar-inherits-parent",
    "--family:var(not-custom);font-family:var(--family,serif)",
    "--family:Noto Sans;font-family:Noto Sans",
    "Noto Sans",
  ],
  [
    "invalid-custom-var-grammar-retains-prior-valid",
    "--family:Noto Sans;--family:var(not-custom);font-family:var(--family,serif)",
    "font-family:monospace",
    "Noto Sans",
  ],
  [
    "escaped-leading-dashes-in-reference",
    "--family:Noto Sans;font-family:var(\\2d \\2d family,serif)",
    "font-family:monospace",
    "Noto Sans",
  ],
  [
    "escaped-leading-dashes-in-declaration",
    "\\2d \\2d Family:Noto Sans;font-family:var(--Family,serif)",
    "font-family:monospace",
    "Noto Sans",
  ],
  [
    "escaped-custom-css-wide-initial",
    "--family:\\69 nitial;font-family:var(--family,serif)",
    "--family:Noto Sans;font-family:Noto Sans",
    "serif",
  ],
  [
    "escaped-fallback-css-wide-inherit",
    "font-family:var(--missing,\\69 nherit)",
    "font-family:Noto Sans",
    "Noto Sans",
  ],
  [
    "empty-fallback-before-family",
    "font-family:var(--missing,) Noto Sans",
    "font-family:monospace",
    "Noto Sans",
  ],
  [
    "sibling-identifier-token-boundary",
    "--a:Noto;--b:Sans;font-family:var(--a)var(--b)",
    "font-family:monospace",
    "Noto Sans",
  ],
  [
    "fallback-token-boundary",
    "font-family:var(--missing,Noto Sans,serif)",
    "font-family:monospace",
    "Noto Sans,serif",
  ],
];
for (const [name, cssText, parentCss, expected] of independentCases) {
  test(name, () => {
    const actual = probe<string>(`
      const parent = document.createElement("div");
      parent.style.cssText = ${JSON.stringify(parentCss)};
      document.body.appendChild(parent);
      const child = document.createElement("span");
      child.style.cssText = ${JSON.stringify(cssText)};
      parent.appendChild(child);
      return getComputedStyle(child).fontFamily;
    `);
    expect(actual).toEqual(expected);
  });
}

test("font resolver is evaluated from the current canonical raw assembler", () => {
  const cssPath = "scripts/dom/dom_computed_style.js";
  const fragments = sharedDomBundleFragments(OWNER_ROOT);
  expect(fragments.filter((fragment) => fragment.sourcePath === cssPath)).toHaveLength(1);
  const source = readFileSync(path.join(OWNER_ROOT, cssPath), "utf8");
  const match = source.match(/function katanaResolvedCssVariableValue\([\s\S]*?\n}/);
  if (!match) throw new Error("Current raw CSS variable resolver is missing");
  const rawContext = createContext({});
  runInContext(rawRuntime, rawContext);
  const evaluated: unknown = runInContext(
    "katanaResolvedCssVariableValue.toString()",
    rawContext,
  );
  expect(evaluated).toBe(match[0]);
});

test.each([
  [
    "acyclic to self-cycle and back invalidates computed values",
    `const node = document.createElement("span");
     document.body.appendChild(node);
     node.style.cssText = "--a:serif;font-family:var(--a,monospace)";
     const acyclic = getComputedStyle(node).fontFamily;
     node.style.cssText = "--a:var(--a,serif);font-family:var(--a,monospace)";
     const cyclic = getComputedStyle(node).fontFamily;
     node.style.cssText = "--a:Noto Sans;font-family:var(--a,monospace)";
     return [acyclic, cyclic, getComputedStyle(node).fontFamily];`,
    ["serif", "monospace", "Noto Sans"],
  ],
  [
    "parent mutation and reparenting start a fresh resolution scope",
    `const parent = document.createElement("div");
     parent.style.fontFamily = "Noto Sans";
     document.body.appendChild(parent);
     const child = document.createElement("span");
     child.style.fontFamily = "var(--missing)";
     parent.appendChild(child);
     const first = getComputedStyle(child).fontFamily;
     parent.style.fontFamily = "serif";
     const changed = getComputedStyle(child).fontFamily;
     const other = document.createElement("div");
     other.style.fontFamily = "monospace";
     document.body.appendChild(other);
     other.appendChild(child);
     return [first, changed, getComputedStyle(child).fontFamily];`,
    ["Noto Sans", "serif", "monospace"],
  ],
  [
    "diamond dependencies retain shared values in either read-root order",
    `const node = document.createElement("span");
     document.body.appendChild(node);
     node.style.cssText = "--a:var(--b),var(--c);--b:var(--d);--c:var(--d);--d:serif;font-family:var(--a)";
     const first = getComputedStyle(node).fontFamily;
     node.style.fontFamily = "var(--c),var(--a)";
     const reversed = getComputedStyle(node).fontFamily;
     node.style.cssText = "--a:var(--b),var(--c);--b:var(--d);--c:var(--d);--d:var(--d);font-family:var(--a,monospace)";
     return [first, reversed, getComputedStyle(node).fontFamily];`,
    ["serif,serif", "serif,serif,serif", "monospace"],
  ],
] as const)("%s", (_name, script, expected) => {
  expect(probe<readonly string[]>(script)).toEqual(expected);
});
