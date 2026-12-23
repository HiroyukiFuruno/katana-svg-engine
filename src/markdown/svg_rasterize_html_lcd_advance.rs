use crate::markdown::svg_rasterize::font::platform::{PlatformFontStrategy, font_platform};
use resvg::usvg;
use skia_safe::{GlyphId, Point};
use skrifa::{
    FontRef, MetadataProvider,
    instance::{LocationRef, Size},
    raw::TableProvider,
};

pub(super) struct Advances {
    size: f32,
    scale: f32,
    correction: f64,
}

impl Advances {
    pub(super) fn for_text(text: &usvg::Text, size: f32, scale: f32) -> Option<Self> {
        // 位置指定された文字や複数の起点を持つ文字列は、元の配置を優先する。
        let [chunk] = text.chunks() else {
            return None;
        };
        let adjusted = chunk.spans().iter().all(|span| {
            span.text_length().is_some()
                && span.length_adjust() == usvg::LengthAdjust::SpacingAndGlyphs
        });
        (adjusted && text.dx().iter().all(|&x| x == 0.0)).then(|| Self {
            size: font_platform().html_layout_font_size(size),
            scale,
            correction: 0.0,
        })
    }

    pub(super) fn apply(
        &mut self,
        source: FontRef<'_>,
        glyphs: &[GlyphId],
        points: &mut [Point],
    ) -> Option<()> {
        let units = std::num::NonZeroU16::new(source.head().ok()?.units_per_em())?;
        let design = source.glyph_metrics(Size::unscaled(), LocationRef::default());
        let scaled = source.glyph_metrics(Size::new(self.size), LocationRef::default());
        let ratio = f64::from(self.size) / f64::from(units.get());
        // 組版済みのカーニングやオフセットを残し、固定小数点への換算差だけを
        // 次の字の原点に加える。丸め境界では1/65536pxの差も描画位置を変える。
        for (&id, point) in glyphs.iter().zip(points) {
            let id = skrifa::GlyphId::new(u32::from(id));
            point.x = (f64::from(point.x) + self.correction * f64::from(self.scale)) as f32;
            self.correction +=
                f64::from(scaled.advance_width(id)?) - f64::from(design.advance_width(id)?) * ratio;
        }
        Some(())
    }
}

#[cfg(test)]
#[path = "svg_rasterize_html_lcd_advance_tests.rs"]
mod tests;
