from __future__ import annotations

import importlib.util
import os
from pathlib import Path
import re
import subprocess
import tempfile
import unittest


ROOT = Path(__file__).parents[1]
SPEC = importlib.util.spec_from_file_location("svg_format", ROOT / "scripts" / "svg_format.py")
if SPEC is None or SPEC.loader is None:
    raise ImportError("svg_format module spec is unavailable")
SVG_FORMAT = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(SVG_FORMAT)

GLOB_NAMES = (
    "colr_model", "colr_outline_model", "filter_convolve_model",
    "filter_input_model", "filter_parser_model", "filter_private_model",
    "paint_server_model", "svgtree_model", "svgtree_parse_model",
    "text_flatten_png_glyph_model", "text_model", "text_writer_model",
    "tree_filter_model", "tree_image_model", "tree_model",
)
EXTRA_NAMES = (
    "box_blur_axis_regression", "component_transfer_identity",
    "converter_id_collision", "filter_internal_boundary",
    "writer_dispatch_boundary", "image_sampling_failure",
    "parser_image_slice_bounds", "svgtree_text_edge",
)


def fixture_paths(root: Path) -> list[Path]:
    source = root / "src"
    paths = [source / f"svg_engine_{name}_tests.rs" for name in GLOB_NAMES]
    paths.extend(source / f"svg_engine_{name}_tests.rs" for name in EXTRA_NAMES)
    return paths


def write_fixture(root: Path, source: str = "async fn fixture() {}\n") -> list[Path]:
    paths = fixture_paths(root)
    for path in paths:
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source, encoding="utf-8")
    return paths


class SvgFormatTest(unittest.TestCase):
    def test_owned_svg_model_tests_are_in_both_rustfmt_recipes(self) -> None:
        root = Path(__file__).parents[1]
        vendor = root / "vendor/svg-engine"
        macro = re.compile(r'owned_svg_model_tests!\s*\(\s*"([^"\n]+)"\s*\)')
        referenced = {
            (path.parent / match).resolve()
            for path in vendor.rglob("*.rs")
            for match in macro.findall(path.read_text(encoding="utf-8"))
        }
        self.assertTrue(referenced)
        child = re.compile(r'#\[path\s*=\s*"([^"\n]*_model_tests\.rs)"\]')
        for recipe, extra in (("fmt", []), ("fmt-check", ["--check"])):
            with self.subTest(recipe=recipe):
                prefix = ["rustfmt", "--edition", "2024", *extra]
                commands = [SVG_FORMAT.format_command(root, check=bool(extra))]
                targets = {
                    path.resolve()
                    for command in commands
                    if command[: len(prefix)] == prefix
                    and ("--check" in command) == bool(extra)
                    for pattern in command[len(prefix) :]
                    for path in root.glob(pattern)
                }
                self.assertTrue(referenced <= targets, referenced - targets)
                children = {
                    (path.parent / match).resolve()
                    for path in targets
                    for match in child.findall(path.read_text(encoding="utf-8"))
                }
                self.assertTrue(children <= targets, children - targets)

    def test_format_repairs_the_same_root_and_check_is_read_only(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            paths = write_fixture(root)
            source = "async fn fixture(){let _x=1;}\n"
            paths[-1].write_text(source, encoding="utf-8")
            with self.assertRaises(subprocess.CalledProcessError):
                SVG_FORMAT.verify(root)
            self.assertEqual(paths[-1].read_text(encoding="utf-8"), source)
            SVG_FORMAT.verify(root, write=True)
            SVG_FORMAT.verify(root)

    def test_all_glob_and_owned_extra_roots_pass_rustfmt(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            write_fixture(root)
            SVG_FORMAT.verify(root)

    def test_missing_owned_root_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            paths = write_fixture(root)
            paths[0].unlink()
            with self.assertRaisesRegex(ValueError, "missing|regular"):
                SVG_FORMAT.verify(root)

    def test_unformatted_macro_fixture_is_rejected_by_rustfmt(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            paths = write_fixture(root)
            paths[-1].write_text("macro_rules! fixture{()=>{fn x(){}}}\n", encoding="utf-8")
            with self.assertRaises(subprocess.CalledProcessError):
                SVG_FORMAT.verify(root)

    def test_unformatted_additional_model_fixture_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            paths = write_fixture(root)
            (paths[0].parent / "svg_engine_additional_model_tests.rs").write_text("fn additional(){let value=1;println!(\"{value}\");}\n", encoding="utf-8")
            with self.assertRaises(subprocess.CalledProcessError):
                SVG_FORMAT.verify(root)

    def test_directory_or_symlink_owned_root_is_rejected(self) -> None:
        with tempfile.TemporaryDirectory() as temporary:
            root = Path(temporary)
            paths = write_fixture(root)
            paths[0].unlink()
            if os.name == "nt":
                paths[0].mkdir()
            else:
                target = root / "target.rs"
                target.write_text("fn fixture() {}\n", encoding="utf-8")
                paths[0].symlink_to(target)
            with self.assertRaisesRegex(ValueError, "regular|symlink"):
                SVG_FORMAT.verify(root)


if __name__ == "__main__":
    unittest.main()
