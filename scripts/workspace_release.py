"""Check that an SVG release advances its dependent Bridge package."""

from pathlib import Path
import re
import subprocess
import sys
import tomllib

ENGINE = Path("Cargo.toml")
BRIDGE = Path("crates/katana-diagram-bridge/Cargo.toml")


def version(source: str) -> tuple[int, int, int]:
    value = tomllib.loads(source)["package"]["version"]
    if not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", value):
        raise ValueError(f"Expected a stable workspace version, got {value}")
    major, minor, patch = value.split(".")
    return int(major), int(minor), int(patch)


def check_release(base: str) -> None:
    if not re.fullmatch(r"[0-9a-f]{40}", base):
        raise ValueError("Expected the full base commit")

    def change(manifest: Path) -> tuple[tuple[int, ...], tuple[int, ...]]:
        before = subprocess.check_output(["git", "show", f"{base}:{manifest.as_posix()}"], text=True)
        return version(before), version(manifest.read_text(encoding="utf-8"))

    previous, engine = change(ENGINE)
    old_bridge, bridge = change(BRIDGE)
    if engine < previous or bridge < old_bridge:
        raise ValueError("A workspace release cannot downgrade a package")
    # Bridge の配布用 manifest は workspace から SVG の版を継承する。
    if engine != previous and bridge == old_bridge:
        raise ValueError("Bump katana-diagram-bridge when releasing katana-svg-engine")


if __name__ == "__main__":
    check_release(sys.argv[1])
