//! KRRのSVG解析・描画とフォント計測を共有するcrate。

pub extern crate self as resvg;

mod css_parser_shared;

pub mod markdown;

#[path = "svg_engine.rs"]
pub mod svg_engine;

pub use svg_engine::{
    resvg::{render, render_node, tiny_skia},
    usvg,
};

#[cfg(feature = "test-support")]
pub mod test_support {
    /// Linuxのフォント計測で文字のx-heightが得られないことを調べる記号フォント。
    pub const SYMBOL_FIXTURE_FONT: &[u8] =
        include_bytes!("../tests/fixtures/fonts/han-kerning/KrrSymbolFixture-Regular.otf");
}
