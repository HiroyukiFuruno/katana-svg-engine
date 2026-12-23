use resvg::usvg;
use skia_safe::{Font, FontHinting, Typeface, font::Edging};

const BOLD_THRESHOLD: i32 = 600;

pub(super) type WeightedSpan<'a> = (&'a usvg::layout::Span, u16);

pub(super) fn spans(text: &usvg::Text) -> Option<impl Iterator<Item = WeightedSpan<'_>>> {
    // usvgは元の順で配置するが、字形のない区間は省くことがある。
    // 対応を確定できない場合は、部分描画する前に通常の描画経路へ戻す。
    let source = text.chunks().iter().flat_map(|chunk| chunk.spans());
    let layout = text.layouted();
    (source.clone().count() == layout.len())
        .then_some(layout.iter().zip(source.map(|span| span.font().weight())))
}

pub(super) fn for_span(face: Typeface, size: f32, scale_x: f32, weight: u16) -> Font {
    // 静的書体では明示された可変軸ではなく、元のfont-weightで合成を判断する。
    let synthesize = needs_bold(weight, *face.font_style().weight());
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

fn needs_bold(weight: u16, actual: i32) -> bool {
    actual < BOLD_THRESHOLD && i32::from(weight) >= BOLD_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::needs_bold;

    #[test]
    fn only_synthesize_missing_bold_weight() {
        assert!(needs_bold(600, 400));
        assert!(!needs_bold(599, 400));
        assert!(!needs_bold(700, 600));
        assert!(!needs_bold(700, 700));
    }
}
