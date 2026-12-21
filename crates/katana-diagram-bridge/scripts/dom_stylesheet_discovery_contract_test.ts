import { expect, test } from "bun:test";
import { createContext, runInContext } from "node:vm";
import { loadSharedDomRuntime } from "./dom-contract-runtime-test-adapter";

const program = await loadSharedDomRuntime("drawio");

function evaluate(script: string): unknown {
  const context = createContext({});
  runInContext(program, context);
  return runInContext(`(() => { ${script} })()`, context);
}

test("deep trees support style discovery from both the root and the leaf", () => {
  const result = evaluate(`
    const root = document.createElement("div");
    const style = document.createElement("style");
    style.textContent = "div { color: tomato }";
    let leaf = root;
    for (let i = 0; i < 12000; i++) {
      const next = { localName: "div", parentNode: leaf, children: [] };
      leaf.children.push(next);
      leaf = next;
    }
    leaf.children.push(style);
    return [root, leaf].map(node => getComputedStyle(node).getPropertyValue("color"));
  `);
  expect(result).toEqual(["tomato", "tomato"]);
});

test("a root style participates in its own cascade, including detached trees", () => {
  expect(evaluate(`
    const style = document.createElement("style");
    style.textContent = "style { color: purple }";
    return getComputedStyle(style).getPropertyValue("color");
  `)).toBe("purple");
});

test("nested stylesheet order tracks insertion, edits, removal and document changes", () => {
  const colors = evaluate(`
    const subject = document.createElement("span");
    const section = document.createElement("section");
    const first = document.createElement("style");
    const last = document.createElement("style");
    const read = () => getComputedStyle(subject).getPropertyValue("color");
    document.body.appendChild(subject);
    document.body.appendChild(section);
    first.textContent = "span { color: red }";
    last.textContent = "span { color: blue }";
    section.appendChild(first);
    const seen = [read()];
    document.body.appendChild(last);
    seen.push(read());
    document.body.removeChild(last);
    document.body.insertBefore(last, section);
    seen.push(read());
    first.textContent = "span { color: orange }";
    seen.push(read());
    section.removeChild(first);
    seen.push(read());
    const other = document.implementation.createHTMLDocument("");
    other.head.appendChild(first);
    seen.push(read());
    document.body.removeChild(subject);
    other.body.appendChild(subject);
    seen.push(read());
    return seen;
  `);
  expect(colors).toEqual(["red", "blue", "red", "orange", "blue", "blue", "orange"]);
});

test.each(["parent", "child"])("rejects a cyclic %s link during style lookup", (link) => {
  const context = createContext({ link });
  runInContext(program, context);
  expect(() => runInContext(`
    const node = document.createElement("div");
    const next = document.createElement("span");
    node.appendChild(next);
    if (link === "child") next.children.push(node);
    else node.parentNode = next;
    getComputedStyle(node).getPropertyValue("color");
  `, context, { timeout: 1000 })).toThrow("cyclic DOM");
});
