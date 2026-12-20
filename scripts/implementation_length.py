"""Apply the shared 200-line check to the SVG and Bridge sources we own."""
from __future__ import annotations

import importlib.util
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[1]
VENDOR = ROOT / "vendor/svg-engine"
SHARED = ROOT / "node_modules/katana-render-validation/scripts/source-quality/file_length.py"


def external_sources() -> set[Path]:
    provenance = json.loads((VENDOR / "PROVENANCE.json").read_bytes())
    files = {VENDOR / entry["destination"] for entry in provenance["files"]}
    if any(VENDOR not in path.parents or ".." in path.parts for path in files):
        raise ValueError("invalid SVG provenance")
    return files - {VENDOR / entry["destination"] for entry in provenance["localFiles"]}


def main(argv: list[str]) -> int:
    spec = importlib.util.spec_from_file_location("validation_file_length", SHARED)
    if not spec or not spec.loader:
        raise ImportError(str(SHARED))
    checker = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(checker)
    if checker.MAX_LINES != 200:
        raise ValueError("expected a 200-line limit")
    options = checker.parse_args(argv)
    external = external_sources()
    if options.mode == "staged":
        staged = {path: n for path, n, _ in checker._index_files(ROOT) if path not in external}
        files = sorted(staged)
        errors = [(path, staged[path]) for path in files if staged[path] > checker.MAX_LINES]
    else:
        paths = (checker._full_files(ROOT) if options.mode == "full"
                 else checker._changed_files(ROOT, options.base))
        files = sorted(set(paths) - external)
        errors = checker.find_violations(files)
    for path, count in errors:
        print(f"{path.relative_to(ROOT)}: {count} lines (limit 200)")
    print(f"{len(files)} owned files checked, {len(errors)} violations")
    return int(bool(errors))


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
