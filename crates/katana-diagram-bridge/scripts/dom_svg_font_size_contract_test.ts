import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const RUNTIME_DIRECTORY = new URL("./dom/", import.meta.url);

function mockFontStyle(values: Record<string, string>) {
  return {
    getPropertyValue: (name: string) => values[name] ?? "",
    getPropertyPriority: () => "",
  };
}

function svgExContext(
  size: string,
  xHeight: number | undefined,
  calls: unknown[][],
  inheritedSize = "16px",
) {
  const root = {
    nodeType: 1,
    parentNode: null as object | null,
    style: mockFontStyle({ "font-family": "Noto Sans", "font-size": inheritedSize }),
    getAttribute: () => null,
  };
  const node = {
    nodeType: 1,
    parentNode: root,
    style: mockFontStyle({ "font-size": size }),
    getAttribute: () => null,
  };
  return createContext({
    KatanaNode: class {},
    KATANA_HTML_NAMESPACE: "http://www.w3.org/1999/xhtml",
    metricNode: node,
    katanaCssText: () => "",
    katanaCascadedStyleValue: (target: typeof root, name: string) =>
      target.style.getPropertyValue(name),
    katanaResolvedTextFamilyValue: (_target: typeof root, value: string) => value,
    katanaMermaidNativeAdvanceRuntime: () => true,
    __katanaMeasureSvgFontXHeight: (
      family: string,
      fontSize: number,
      weight: number,
      italic: boolean,
    ) => {
      calls.push([family, fontSize, weight, italic]);
      return xHeight;
    },
  });
}

function resolveSvgExSize(size: string, xHeight: number | undefined) {
  const calls: unknown[][] = [];
  const context = svgExContext(size, xHeight, calls);
  for (const name of ["dom_text_font_context.js", "dom_text_measure.js"]) {
    runInContext(readFileSync(new URL(name, RUNTIME_DIRECTORY), "utf8"), context);
  }
  const result = runInContext(
    `({fontSize: katanaResolvedNodeTextFont(metricNode).size,
      lineHeightSize: katanaInheritedFontSize(metricNode)})`,
    context,
  ) as { fontSize: number; lineHeightSize: number };
  return { ...result, calls };
}

function resolveLegacySvgFontSize(size: string, inheritedSize: string) {
  const context = svgExContext(size, 7.5, [], inheritedSize);
  for (const name of ["dom_text_font_context.js", "dom_text_measure.js"]) {
    runInContext(readFileSync(new URL(name, RUNTIME_DIRECTORY), "utf8"), context);
  }
  return runInContext("katanaInheritedFontSize(metricNode)", context) as number;
}

test("SVG ex size uses inherited font x-height in both layout paths", () => {
  const resolved = resolveSvgExSize("4ex", 7.5);
  expect(resolved.fontSize).toBe(30);
  expect(resolved.lineHeightSize).toBe(30);
  expect(resolved.calls).toEqual([
    ["Noto Sans", 16, 400, false],
    ["Noto Sans", 16, 400, false],
  ]);
});

test("SVG ex uses the CSS fallback only when the selected font has no x-height", () => {
  const resolved = resolveSvgExSize("4ex", undefined);
  expect(resolved.fontSize).toBe(32);
  expect(resolved.lineHeightSize).toBe(32);
});

test("legacy line-height size keeps negative values and cascades invalid values", () => {
  expect(resolveLegacySvgFontSize("-2em", "16px")).toBe(-32);
  expect(resolveLegacySvgFontSize("invalid", "20px")).toBe(20);
  expect(resolveLegacySvgFontSize("initial", "20px")).toBe(20);
});
