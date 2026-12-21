import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const RUNTIME_DIRECTORY = new URL("./dom/", import.meta.url);

type SvgMetricCell = { x: number; y: number; width: number; height: number };
type SvgMetrics = {
  advance: number;
  ascent: number;
  descent: number;
  layoutAscent?: number | null | undefined;
  inkLeft?: number;
  inkTop?: number;
  inkRight?: number;
  inkBottom?: number;
};

function measureNativeSvgMetricCell(
  metrics: SvgMetrics,
  dominantBaseline = "auto",
  xHeight?: number,
): SvgMetricCell {
  const { context } = svgMetricContext(metrics, dominantBaseline, xHeight);
  for (const name of [
    "dom_css_style.js",
    "dom_computed_style.js",
    "dom_text_metrics.js",
    "dom_text_font_context.js",
    "svg_transform_bounds.js",
    "dom_layout.js",
    "dom_text_measure.js",
  ]) {
    runInContext(readFileSync(new URL(name, RUNTIME_DIRECTORY), "utf8"), context);
  }
  const box = runInContext(
    'katanaAnchoredTextNodeBox(metricNode, "x", 10, 20)',
    context,
  ) as SvgMetricCell;
  return { x: box.x, y: box.y, width: box.width, height: box.height };
}

function measureSvgFallbackMetricCell(
  metrics: SvgMetrics,
  dominantBaseline: string,
  xHeight: number,
  positioned: boolean,
): { box: SvgMetricCell; nativeMetricCalls: number } {
  const { context, nativeMetricCalls } = svgMetricContext(
    metrics,
    dominantBaseline,
    xHeight,
    false,
  );
  for (const name of [
    "dom_css_style.js",
    "dom_computed_style.js",
    "dom_text_metrics.js",
    "dom_text_font_context.js",
    "svg_transform_bounds.js",
    "dom_layout.js",
    "dom_text_measure.js",
    "dom_text_fragment_layout.js",
    "dom_text_run_lines.js",
  ]) {
    runInContext(readFileSync(new URL(name, RUNTIME_DIRECTORY), "utf8"), context);
  }
  const expression = positioned
    ? `(() => {
        const font = katanaResolvedNodeTextFont(metricNode);
        return katanaPositionedTextRunBox({ node: metricNode, font, x: 10, y: 20, width: 10 }, 0);
      })()`
    : 'katanaAnchoredTextNodeBox(metricNode, "x", 10, 20)';
  const box = runInContext(expression, context) as SvgMetricCell;
  return {
    box: { x: box.x, y: box.y, width: box.width, height: box.height },
    nativeMetricCalls: nativeMetricCalls.length,
  };
}

function svgMetricContext(
  metrics: SvgMetrics,
  dominantBaseline: string,
  xHeight?: number,
  nativeAdvanceEligible = true,
) {
  const nativeMetricCalls: number[] = [];
  const context = createContext({
    KatanaNode: class {},
    KATANA_HTML_NAMESPACE: "http://www.w3.org/1999/xhtml",
    __katanaMermaidDiagramType: "flowchart",
    __katanaMeasureSvgTextMetrics: () => {
      nativeMetricCalls.push(1);
      return metrics;
    },
    __katanaMeasureSvgFontXHeight: () => xHeight,
    parentNode: {
      nodeType: 1,
      parentNode: null,
      style: {
        getPropertyValue: (name: string) => {
          if (name === "dominant-baseline") return dominantBaseline;
          if (name === "letter-spacing" && !nativeAdvanceEligible) return "1px";
          return "";
        },
        getPropertyPriority: () => "",
      },
      getAttribute: () => null,
    },
    metricNode: {
      namespaceURI: "http://www.w3.org/2000/svg",
      nodeType: 1,
      localName: "text",
      parentNode: null as object | null,
      children: [],
      style: { getPropertyValue: () => "", getPropertyPriority: () => "" },
      getAttribute: () => "",
    },
  });
  runInContext("metricNode.parentNode = parentNode", context);
  return { context, nativeMetricCalls };
}

test("optional layout ascent changes the SVG cell top without replacing ink bounds", () => {
  const metrics = {
    advance: 20,
    ascent: 11.3,
    descent: 3.2,
    inkLeft: -2,
    inkTop: -8,
    inkRight: 22,
    inkBottom: 4,
  };
  const natural = measureNativeSvgMetricCell(metrics);
  const adjusted = measureNativeSvgMetricCell({ ...metrics, layoutAscent: 15 });
  const zero = measureNativeSvgMetricCell({ ...metrics, layoutAscent: 0 });
  const overhang = measureNativeSvgMetricCell({ ...metrics, layoutAscent: 15, inkTop: -20 });

  expect(natural).toEqual({ x: 8, y: 9, width: 24, height: 15 });
  expect(adjusted).toEqual({ x: 8, y: 5, width: 24, height: 19 });
  expect(zero).toEqual({ x: 8, y: 12, width: 24, height: 12 });
  expect(overhang).toEqual({ x: 8, y: 0, width: 24, height: 24 });
});

test("dominant baseline middle shifts native SVG metrics by half the selected font x-height", () => {
  const metrics = { advance: 10, ascent: 8, descent: 2 };
  const baseline = measureNativeSvgMetricCell(metrics, "alphabetic");
  const middle = measureNativeSvgMetricCell(metrics, "middle", 7.3125);
  const missingMetric = measureNativeSvgMetricCell(metrics, "middle");
  const unsupported = measureNativeSvgMetricCell(metrics, "central", 7.3125);

  expect(middle.y).toBeCloseTo(baseline.y + 7.3125 / 2, 10);
  expect(missingMetric.y).toBeCloseTo(baseline.y + 16 * 0.25, 10);
  expect(unsupported.y).toBe(baseline.y);
});

test("middle baseline offset is preserved in SVG metric and positioned-run fallbacks", () => {
  const metrics = { advance: 10, ascent: 8, descent: 2 };
  for (const positioned of [false, true]) {
    const baseline = measureSvgFallbackMetricCell(metrics, "alphabetic", 7.3125, positioned);
    const middle = measureSvgFallbackMetricCell(metrics, "middle", 7.3125, positioned);

    expect(baseline.nativeMetricCalls).toBe(0);
    expect(middle.nativeMetricCalls).toBe(0);
    assertMiddleBaselineShift(middle.box, baseline.box, 7.3125 / 2);
  }
});

function assertMiddleBaselineShift(actual: SvgMetricCell, baseline: SvgMetricCell, offset: number) {
  expect(actual.y).toBeCloseTo(baseline.y + offset, 10);
}

test.each([
  ["NaN", Number.NaN],
  ["infinity", Number.POSITIVE_INFINITY],
  ["negative", -1],
  ["null", null],
  ["explicit undefined", undefined],
] as const)("invalid optional layout ascent is rejected: %s", (_label, layoutAscent) => {
  expect(() =>
    measureNativeSvgMetricCell({ advance: 20, ascent: 11, descent: 3, layoutAscent }),
  ).toThrow("native SVG font metrics are invalid");
});
