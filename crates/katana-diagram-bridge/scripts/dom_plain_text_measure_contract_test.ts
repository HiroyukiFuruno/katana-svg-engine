import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { createContext, runInContext } from "node:vm";

const RUNTIME_DIRECTORY = new URL("./dom/", import.meta.url);

function measureSvgPath(pathData: string) {
  const context = createContext({ pathData });
  for (const name of ["dom_layout.js", "svg_path_bounds.js", "dom_svg_path_native.js"]) {
    runInContext(readFileSync(new URL(name, RUNTIME_DIRECTORY), "utf8"), context);
  }
  return runInContext("katanaSvgParsedPathBox(pathData)", context, { timeout: 1000 }) as {
    x: number;
    y: number;
    width: number;
    height: number;
  } | null;
}

test("truncated SVG path operands terminate without changing valid geometry", () => {
  expect(measureSvgPath("M 10")).toBeNull();
  const validBounds = {
    x: 10,
    y: 20,
    width: 20,
    height: 20,
    w: 20,
    h: 20,
  };
  expect(measureSvgPath("M 10 20 L 30 40")).toEqual(validBounds);
  expect(measureSvgPath("M 10 20 L 30 40 100 L 400 500")).toEqual(validBounds);
});

function measurePlainText(diagramType: string, text: string) {
  const context = createContext({
    KatanaNode: class {},
    __katanaMermaidDiagramType: diagramType,
    textInput: text,
  });
  for (const name of ["dom_text_metrics.js", "dom_text_measure.js", "dom_canvas_context.js"]) {
    runInContext(readFileSync(new URL(name, RUNTIME_DIRECTORY), "utf8"), context);
  }
  return {
    value: runInContext("katanaMeasuredTextValue(textInput)", context) as string,
    domWidth: runInContext("katanaTextWidth(textInput)", context) as number,
    canvasWidth: runInContext('katanaCanvasTextWidth(textInput, "16px Arial")', context) as number,
  };
}

type SvgShapeCase = {
  tag: "circle" | "ellipse" | "rect";
  attributes: Record<string, string>;
  expected: { x: number; y: number; width: number; height: number };
};

function measureSvgShapes(cases: SvgShapeCase[]) {
  const context = createContext({ KatanaNode: class {}, shapeCases: cases });
  for (const name of ["svg_transform_bounds.js", "dom_layout.js", "dom_measure.js"]) {
    runInContext(readFileSync(new URL(name, RUNTIME_DIRECTORY), "utf8"), context);
  }
  return runInContext(
    `shapeCases.map(({ tag, attributes }) => {
      const node = {
        localName: tag,
        getAttribute: (name) => attributes[name] ?? null,
        children: [],
      };
      return {
        visible: katanaVisibleMeasuredBox(node),
        accurate: katanaVisibleMeasuredBoxAccurate(node),
      };
    })`,
    context,
  ) as Array<{
    visible: { x: number; y: number; width: number; height: number };
    accurate: { x: number; y: number; width: number; height: number };
  }>;
}

test("round SVG shapes use cx/cy/radii before unrelated explicit box attributes", () => {
  const cases: SvgShapeCase[] = [
    {
      tag: "circle",
      attributes: { x: "100", y: "200", width: "14", height: "14", cx: "20", cy: "30", r: "7" },
      expected: { x: 13, y: 23, width: 14, height: 14 },
    },
    {
      tag: "ellipse",
      attributes: {
        x: "100",
        y: "200",
        width: "16",
        height: "10",
        cx: "20",
        cy: "30",
        rx: "8",
        ry: "5",
      },
      expected: { x: 12, y: 25, width: 16, height: 10 },
    },
    {
      tag: "rect",
      attributes: { x: "100", y: "200", width: "16", height: "10" },
      expected: { x: 100, y: 200, width: 16, height: 10 },
    },
  ];
  for (const [index, result] of measureSvgShapes(cases).entries()) {
    const current = cases[index];
    if (!current) throw new Error(`missing SVG shape case at index ${index}`);
    const expected = current.expected;
    expect(result.visible).toMatchObject(expected);
    expect(result.accurate).toMatchObject(expected);
  }
});

test("DOM and Canvas measure entity-looking plain text literally for every diagram", () => {
  for (const diagram of ["block", "classDiagram", "c4Dynamic", "flowchart", "treemap"]) {
    const nbsp = measurePlainText(diagram, "\u00A0");
    for (const literal of ["&nbsp;", "&amp;nbsp;", "&#160;", "&#xA0;"]) {
      const measured = measurePlainText(diagram, literal);
      expect(measured.value).toBe(literal);
      expect(measured.domWidth).toBeGreaterThan(nbsp.domWidth);
      expect(measured.canvasWidth).toBeGreaterThan(nbsp.canvasWidth);
    }
  }
});

test("already decoded NBSP has the same advance as a space without changing its text", () => {
  for (const diagram of ["block", "classDiagram", "c4Dynamic", "flowchart", "treemap"]) {
    const nbsp = measurePlainText(diagram, "\u00A0");
    const space = measurePlainText(diagram, " ");
    expect(nbsp.value).toBe("\u00A0");
    expect(nbsp.domWidth).toBe(space.domWidth);
    expect(nbsp.canvasWidth).toBe(space.canvasWidth);
  }
});

test("Drawio plain HTML label measurement preserves direct div rows", () => {
  const context = createContext({
    __katanaDrawioRequest: {},
    label: {
      localName: "div",
      _textContent: "External",
      children: [
        {
          localName: "div",
          _textContent: "",
          children: [{ localName: "#text", _textContent: "Users", children: [] }],
        },
        { localName: "br", _textContent: "", children: [] },
        { localName: "#text", _textContent: "Access", children: [] },
      ],
    },
  });
  runInContext(
    readFileSync(new URL("dom_drawio_label_measure.js", RUNTIME_DIRECTORY), "utf8"),
    context,
  );
  expect(runInContext("katanaDrawioLabelLines(label)", context)).toEqual([
    "External",
    "Users",
    "",
    "Access",
  ]);
});

const MIXED_C4_RUN_SCRIPT = `(() => {
  const ns = "http://www.w3.org/2000/svg";
  const group = document.createElementNS(ns, "g");
  group.style.setProperty("font-weight", "bold");
  const outer = document.createElementNS(ns, "tspan");
  outer.style.setProperty("font-family", "Open Sans, sans-serif");
  outer.style.setProperty("font-size", "14px");
  for (const [weight, text] of [["normal", "Banking System"], ["bold", " F Queue"]]) {
    const inner = document.createElementNS(ns, "tspan");
    inner.setAttribute("font-weight", weight);
    inner.textContent = text;
    outer.appendChild(inner);
  }
  group.appendChild(outer);
  const normal = document.createElementNS(ns, "tspan");
  normal.style.setProperty("font-family", "Open Sans, sans-serif");
  normal.style.setProperty("font-size", "14px");
  normal.setAttribute("font-weight", "normal");
  normal.textContent = "Banking System F Queue";
  return {
    mixed: outer.getComputedTextLength(),
    sum: outer.children[0].getComputedTextLength() + outer.children[1].getComputedTextLength(),
    flattenedNormal: normal.getComputedTextLength(),
    nativeInstalled: typeof globalThis.__katanaMeasureText === "function",
  };
})()`;
