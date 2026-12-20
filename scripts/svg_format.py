"""Check authored SVG test trees that cargo fmt cannot discover through macros."""
import argparse
from pathlib import Path
import subprocess


REQUIRED = frozenset((
    "src/svg_engine_box_blur_axis_regression_tests.rs",
    "src/svg_engine_colr_model_tests.rs",
    "src/svg_engine_colr_outline_model_tests.rs",
    "src/svg_engine_component_transfer_identity_tests.rs",
    "src/svg_engine_converter_id_collision_tests.rs",
    "src/svg_engine_filter_convolve_model_tests.rs",
    "src/svg_engine_filter_input_model_tests.rs",
    "src/svg_engine_filter_internal_boundary_tests.rs",
    "src/svg_engine_filter_parser_model_tests.rs",
    "src/svg_engine_filter_private_model_tests.rs",
    "src/svg_engine_image_sampling_failure_tests.rs",
    "src/svg_engine_paint_server_model_tests.rs",
    "src/svg_engine_parser_image_slice_bounds_tests.rs",
    "src/svg_engine_svgtree_model_tests.rs",
    "src/svg_engine_svgtree_parse_model_tests.rs",
    "src/svg_engine_svgtree_text_edge_tests.rs",
    "src/svg_engine_text_flatten_png_glyph_model_tests.rs",
    "src/svg_engine_text_model_tests.rs",
    "src/svg_engine_text_writer_model_tests.rs",
    "src/svg_engine_tree_filter_model_tests.rs",
    "src/svg_engine_tree_image_model_tests.rs",
    "src/svg_engine_tree_model_tests.rs",
    "src/svg_engine_writer_dispatch_boundary_tests.rs",
))


def format_command(root: Path, *, check: bool) -> list[str]:
    source = root / "src"
    if source.is_symlink() or not source.is_dir():
        raise ValueError("missing or symlinked source directory")
    roots = REQUIRED.union(
        entry.relative_to(root).as_posix() for entry in source.glob("svg_engine_*_model_tests.rs")
    )
    for name in sorted(roots):
        path = root / name
        if path.is_symlink() or not path.is_file():
            raise ValueError(f"missing or non-regular SVG test root: {name}")
    flags = ["--check"] if check else []
    return ["rustfmt", "--edition", "2024", *flags, *sorted(roots)]


def verify(root: Path, *, write: bool = False) -> None:
    subprocess.run(format_command(root, check=not write), cwd=root, check=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("--write", action="store_true", help="apply formatting instead of checking")
    verify(Path(__file__).resolve().parents[1], write=parser.parse_args().write)
