globalThis.getComputedStyle = (node) => katanaComputedStyle(node);

function katanaComputedStyle(node) {
  return {
    get width() {
      return `${katanaComputedStyleBox(node).width}px`;
    },
    get height() {
      return `${katanaComputedStyleBox(node).height}px`;
    },
    display: "block",
    fontSize: katanaComputedFontSize(node),
    get fontFamily() {
      return katanaComputedFontFamily(node);
    },
    getPropertyValue(name) {
      return katanaComputedPropertyValue(node, this, name);
    },
  };
}

function katanaComputedFontSize(node) {
  return katanaComputedStyleValue(node, "font-size") || "16px";
}

function katanaComputedFontFamily(node) {
  return katanaResolvedNodeTextFamily(node);
}

function katanaComputedPropertyValue(node, style, name) {
  if (name === "font-family") return style.fontFamily;
  return katanaComputedStyleValue(node, name) || style[name] || "";
}

function katanaComputedStyleBox(node) {
  if (node) {
    return katanaElementClientBox(node);
  }
  return katanaBox(0, 0, 0, 0);
}

function katanaComputedStyleValue(node, name) {
  return (
    [katanaCascadedStyleValue(node, name, katanaCssText(node))]
      .filter(Boolean)
      .concat([katanaDefaultComputedStyleValue(name)])[0] ?? ""
  );
}

function katanaDefaultComputedStyleValue(name) {
  if (/^(padding|margin|border).*/.test(name)) {
    return "0px";
  }
  return "";
}

function katanaCloseCssVariableComponent(state, property, references, stack, active) {
  const component = [];
  let member;
  do {
    member = stack.pop();
    active.delete(member);
    state.checked.add(member);
    component.push(member);
  } while (member !== property);
  if (component.length > 1 || references?.includes(property)) {
    for (const cyclic of component) state.cyclic.add(cyclic);
  }
}

function katanaVisitCssVariableGraph(
  state,
  element,
  css,
  property,
  indices,
  lowLinks,
  stack,
  active,
) {
  const index = indices.size;
  indices.set(property, index);
  lowLinks.set(property, index);
  stack.push(property);
  active.add(property);
  const specified = katanaOwnCustomPropertyValue(element, property, css);
  state.declarations.set(property, specified);
  const keyword = globalThis.katanaCssWideKeyword(specified);
  const references =
    specified === undefined ||
    ["initial", "inherit", "unset", "revert", "revert-layer"].includes(keyword)
      ? []
      : globalThis.katanaCssVariableReferences(specified);
  state.dependencies.set(property, references);
  for (const dependency of references ?? []) {
    if (state.checked.has(dependency)) continue;
    if (!indices.has(dependency)) {
      katanaVisitCssVariableGraph(
        state,
        element,
        css,
        dependency,
        indices,
        lowLinks,
        stack,
        active,
      );
      lowLinks.set(property, Math.min(lowLinks.get(property), lowLinks.get(dependency)));
    } else if (active.has(dependency)) {
      lowLinks.set(property, Math.min(lowLinks.get(property), indices.get(dependency)));
    }
  }
  if (lowLinks.get(property) !== index) return;
  katanaCloseCssVariableComponent(state, property, references, stack, active);
}

function katanaResolvedCssVariableValue(node, value, css) {
  const states = new Map();
  const read = (element, name) => {
    if (!element) return undefined;
    let state = states.get(element);
    if (!state) {
      state = {
        values: new Map(),
        declarations: new Map(),
        dependencies: new Map(),
        checked: new Set(),
        cyclic: new Set(),
      };
      states.set(element, state);
    }
    if (state.values.has(name)) return state.values.get(name);
    if (!state.checked.has(name)) {
      /* WHY: 値を確定する前に強連結成分全体を無効化し、重なる循環を途中のcacheで切らない。 */
      const indices = new Map();
      const lowLinks = new Map();
      const stack = [];
      const active = new Set();
      katanaVisitCssVariableGraph(state, element, css, name, indices, lowLinks, stack, active);
    }
    const specified = state.declarations.get(name);
    const keyword = globalThis.katanaCssWideKeyword(specified);
    if (
      specified === undefined ||
      ["inherit", "unset", "revert", "revert-layer"].includes(keyword)
    ) {
      const inherited = read(element.parentNode, name);
      state.values.set(name, inherited);
      return inherited;
    }
    const computed =
      keyword === "initial" || state.cyclic.has(name) || !state.dependencies.get(name)
        ? undefined
        : globalThis.katanaSubstituteCssVariables(specified, (dependency) =>
            read(element, dependency),
          );
    state.values.set(name, computed);
    return computed;
  };
  return globalThis.katanaSubstituteCssVariables(value, (name) => read(node, name));
}

function katanaResolvedTextFamilyValue(node, value, css) {
  if (!/var\s*\(/i.test(value) && !value.includes("\\")) return value;
  /* WHY: custom property は宣言された要素で計算してから継承し、子の変数で親の値を再解釈しない。 */
  const resolved = katanaResolvedCssVariableValue(node, value, css);
  if (resolved === undefined || !globalThis.katanaValidCssFontFamily(resolved)) return "";
  return globalThis.katanaCssWideKeyword(resolved) ?? resolved;
}

function katanaResolvedNodeTextFamily(node) {
  const chain = [];
  for (let current = node; current; current = current.parentNode) chain.push(current);
  const css = katanaCssText(node);
  return chain
    .reverse()
    .reduce(
      (family, element) =>
        katanaInheritedTextValue(
          katanaResolvedTextFamilyValue(
            element,
            katanaOwnTextFontValue(element, "font-family", css),
            css,
          ),
          family,
          KATANA_DEFAULT_TEXT_FONT.family,
        ),
      KATANA_DEFAULT_TEXT_FONT.family,
    );
}
