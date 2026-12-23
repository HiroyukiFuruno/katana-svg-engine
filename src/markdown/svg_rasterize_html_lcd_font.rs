use resvg::usvg;
use skia_safe::{Font, FontHinting, Typeface, font::Edging};

const BOLD_THRESHOLD: i32 = 600;

pub(super) fn for_span(face: Typeface, size: f32, scale_x: f32, span: &usvg::layout::Span) -> Font {
    // usvgは明示軸がなければCSSのfont-weightをwghtに格納する。
    // 実太字を持たない代替書体でも字送りを保ち、描画時だけ太さを補う。
    let synthesize = needs_bold(&span.variations, *face.font_style().weight());
    let mut font = Font::new(face, size);
    font.set_scale_x(scale_x)
        .set_subpixel(true)
        .set_linear_metrics(true)
        .set_baseline_snap(true)
        .set_hinting(FontHinting::Normal)
        .set_edging(Edging::SubpixelAntiAlias)
        .set_embolden(synthesize);
    font
}

fn needs_bold(axes: &[usvg::FontVariation], actual: i32) -> bool {
    actual < BOLD_THRESHOLD
        && axes
            .iter()
            .any(|axis| axis.tag == *b"wght" && axis.value >= BOLD_THRESHOLD as f32)
}

#[cfg(test)]
mod tests {
    use super::{needs_bold, usvg::FontVariation};

    #[test]
    fn only_synthesize_missing_bold_weight() {
        let weight = |value| FontVariation::new(*b"wght", value);
        assert!(needs_bold(&[weight(600.0)], 400));
        assert!(!needs_bold(&[weight(599.0)], 400));
        assert!(!needs_bold(&[weight(700.0)], 600));
        assert!(!needs_bold(&[weight(700.0)], 700));
        assert!(!needs_bold(&[FontVariation::new(*b"wdth", 700.0)], 400));
        assert!(!needs_bold(&[], 400));
    }
}
