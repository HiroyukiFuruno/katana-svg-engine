import { createContext, runInContext } from "node:vm";
import path from "node:path";
import { RuntimeBundleDefinition, type RuntimeBundleName } from "./bundle/runtime_bundle";
import { RuntimeRollupBundler } from "./bundle/runtime-rollup-bundler";
import { sharedDomBundleFragments } from "./bundle/shared-dom-fragments";

const OWNER_ROOT = path.resolve(import.meta.dir, "..");
const cache = new Map<RuntimeBundleName, Promise<string>>();

/** Load the same parser/CSS-variable wrapper used by production bundle generation. */
export function loadSharedDomRuntime(name: RuntimeBundleName): Promise<string> {
  const existing = cache.get(name);
  if (existing !== undefined) return existing;
  const definition = new RuntimeBundleDefinition(
    name,
    `dom-contract-${name}.js`,
    sharedDomBundleFragments(OWNER_ROOT),
    "",
  );
  const generated = new RuntimeRollupBundler(OWNER_ROOT).bundle(definition);
  cache.set(name, generated);
  return generated;
}

export function createDomProbe(program: string) {
  return function probe<T>(script: string): T {
    const context = createContext({});
    runInContext(program, context);
    return runInContext(`(() => { ${script} })()`, context) as T;
  };
}
