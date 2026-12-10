import path from "node:path";

export class RuntimeBundlePaths {
  constructor(
    private readonly root: string,
    private readonly generatedDirectory: string,
  ) {}

  generatedPath(outputFile: string): string {
    return path.join(this.root, this.generatedDirectory, outputFile);
  }

  checksumManifestPath(): string {
    return this.generatedPath("runtime-bundles.sha256");
  }

  relative(target: string): string {
    return path.relative(this.root, target);
  }

  resolve(relative: string): string {
    return path.join(this.root, relative);
  }
}
