function katanaCssComputedStyleValue(node, name) {
  if (!node) {
    return "";
  }
  return katanaCssRuleValue(katanaCssText(node), node, name);
}

function katanaCssText(node) {
  const root = katanaCssRoot(node);
  return katanaCssStyleNodes(root)
    .map((styleNode) => styleNode.textContent)
    .join("\n");
}

function katanaCssRoot(node) {
  const ancestors = new Set();
  let root = node;
  while (root?.parentNode) {
    if (ancestors.has(root)) throw new Error("cyclic DOM parent link");
    ancestors.add(root);
    root = root.parentNode;
  }
  return root || document.documentElement;
}

function katanaCssStyleNodes(root) {
  if (!root) return [];
  const styles = [];
  const ancestors = new Set();
  // 同じ優先度では後の宣言が勝つ。祖先の次の子だけを記録して文書順を保つ。
  const levels = [{ children: [root], next: 0 }];
  while (levels.length) {
    const level = levels[levels.length - 1];
    if (level.next === level.children.length) {
      ancestors.delete(level.parent);
      levels.pop();
      continue;
    }
    const node = level.children[level.next++];
    if (katanaIsCssStyleNode(node)) styles.push(node);
    if (!node.children) continue;
    const children = Array.isArray(node.children) ? node.children : Array.from(node.children);
    if (!children.length) continue;
    if (ancestors.has(node)) throw new Error("cyclic DOM child link");
    ancestors.add(node);
    levels.push({ parent: node, children, next: 0 });
  }
  return styles;
}

function katanaIsCssStyleNode(node) {
  return node.localName === "style";
}

function katanaCssRuleValue(cssText, node, name) {
  return katanaCssRuleDeclaration(cssText, node, name)?.value ?? "";
}

function katanaCssRuleDeclaration(cssText, node, name) {
  let selected;
  for (const rule of cssText.matchAll(/([^{}]+)\{([^{}]+)\}/g)) {
    if (!katanaCssRuleMatchesNode(rule[1], node)) continue;
    const declaration = katanaCssDeclaration(rule[2], name);
    if (declaration && (declaration.priority || !selected?.priority)) selected = declaration;
  }
  return selected;
}

function katanaCascadedStyleValue(node, name, cssText) {
  const inline = node?.style?.getPropertyValue?.(name) ?? "";
  if (inline && node?.style?.getPropertyPriority?.(name) === "important") return inline;
  const declaration = katanaCssRuleDeclaration(cssText, node, name);
  if (declaration?.priority && node?.style?.getPropertyPriority?.(name) !== "important") {
    return declaration.value;
  }
  return inline || declaration?.value || "";
}

function katanaCssRuleMatchesNode(selectorText, node) {
  return selectorText.split(",").some((selector) => katanaCssSelectorMatchesNode(node, selector));
}

function katanaCssSelectorMatchesNode(node, selector) {
  const parts = String(selector).trim().split(/\s+/).filter(Boolean);
  if (parts.length === 0) {
    return false;
  }
  return katanaCssSelectorTailMatches(node, parts, parts.length - 1);
}

function katanaCssSelectorTailMatches(node, parts, index) {
  if (!node || !katanaCssSimpleSelectorMatches(node, parts[index])) {
    return false;
  }
  if (index === 0) {
    return true;
  }
  return katanaCssAncestorMatches(node.parentNode, parts, index - 1);
}

function katanaCssAncestorMatches(node, parts, index) {
  if (!node) {
    return false;
  }
  if (katanaCssSelectorTailMatches(node, parts, index)) {
    return true;
  }
  return katanaCssAncestorMatches(node.parentNode, parts, index);
}

function katanaCssSimpleSelectorMatches(node, selector) {
  const normalized = katanaCssSimpleSelector(selector);
  if (normalized === "*") {
    return true;
  }
  if (normalized === ":root") {
    return node === document.documentElement;
  }
  return [
    katanaCssSelectorTagMatches(node, normalized),
    katanaCssSelectorIdMatches(node, normalized),
    katanaCssSelectorClassesMatch(node, normalized),
    katanaCssSelectorAttributesMatch(node, normalized),
  ].every(Boolean);
}

function katanaCssSimpleSelector(selector) {
  return String(selector)
    .trim()
    .replace(/:{1,2}(?!root\b)[a-zA-Z-]+(?:\([^)]*\))?/g, "");
}

function katanaCssSelectorTagMatches(node, selector) {
  const tag = selector.match(/^[a-zA-Z][a-zA-Z0-9:_-]*/)?.[0];
  return tag ? node.localName === tag.toLowerCase() : true;
}

function katanaCssSelectorIdMatches(node, selector) {
  const id = selector.match(/#([a-zA-Z0-9_-]+)/)?.[1];
  return id ? node.id === id : true;
}

function katanaCssSelectorClassesMatch(node, selector) {
  const classNames = String(node.className ?? "")
    .split(/\s+/)
    .filter(Boolean);
  return Array.from(selector.matchAll(/\.([a-zA-Z0-9_-]+)/g))
    .map((match) => match[1])
    .every((className) => classNames.includes(className));
}

function katanaCssSelectorAttributesMatch(node, selector) {
  return Array.from(selector.matchAll(/\[([a-zA-Z0-9:_-]+)(?:="([^"]*)")?\]/g))
    .map((match) => katanaCssSelectorAttributeMatches(node, match[1], match[2]))
    .every(Boolean);
}

function katanaCssSelectorAttributeMatches(node, name, value) {
  const actual = node.getAttribute?.(name);
  return value === undefined ? actual !== null : actual === value;
}

function katanaCssDeclaration(declarations, name) {
  let selected;
  for (const entry of katanaCssEntries(declarations)) {
    if (entry.name !== name) continue;
    if (entry.priority || !selected?.priority) selected = entry;
  }
  return selected;
}

function katanaOwnCustomPropertyValue(node, name, css) {
  const inline = node?.style?.getPropertyValue?.(name) ?? "";
  const priority = node?.style?.getPropertyPriority?.(name);
  if (inline && priority === "important") return inline;
  const declaration = katanaCssRuleDeclaration(css, node, name);
  if (declaration?.priority && priority !== "important") return declaration.value;
  return inline || declaration?.value;
}
