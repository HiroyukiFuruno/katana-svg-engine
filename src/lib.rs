//! KRRのSVG解析・描画とフォント計測を共有するcrate。

pub extern crate self as resvg;

#[cfg(test)]
pub(crate) use katana_render_support::test_support::test_verdict;

mod css_parser_shared;

pub mod markdown;

#[path = "svg_engine.rs"]
pub mod svg_engine;

pub use svg_engine::{
    resvg::{render, render_node, tiny_skia},
    usvg,
};
