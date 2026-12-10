import { z } from "zod";

export const astObject = z.record(z.string(), z.unknown());
export const astSpan = z.object({
  start: z.number().int().positive(),
  end: z.number().int().positive(),
});

export function browserAstNodes(
  value: unknown,
  method = "",
  owner: Record<string, unknown> | null = null,
): { node: Record<string, unknown>; method: string; owner: Record<string, unknown> | null }[] {
  if (Array.isArray(value)) return value.flatMap((child) => browserAstNodes(child, method, owner));
  const parsed = astObject.safeParse(value);
  if (!parsed.success) return [];
  const node = parsed.data;
  if (node.type === "ClassMethod" || node.type === "MethodProperty") {
    owner = node;
    const key = astObject.parse(node.key);
    method = key.type === "Identifier" && typeof key.value === "string" ? key.value : "";
  }
  return [
    { node, method, owner },
    ...Object.entries(node)
      .filter(([key]) => key !== "span")
      .flatMap(([, child]) => browserAstNodes(child, method, owner)),
  ];
}
