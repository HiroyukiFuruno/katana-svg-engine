//! KRR由来のSVG rasterize入口。
//!
//! `svg_rasterize`本体はKRRのmarkdown・HTML・resource境界をそのまま参照する。
//! この候補では入口と公開型を固定し、未移管の共有サービスをstub化しない。

pub use katana_render_support::color_preset;

#[path = "svg_rasterize.rs"]
pub mod svg_rasterize;
