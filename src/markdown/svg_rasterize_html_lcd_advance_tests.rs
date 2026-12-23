use super::super::{
    LinuxLcdText, font,
    tests::{text_node, text_tree, text_tree_with_body},
};
use super::{Advances, FontRef, MetadataProvider, Point};

const CJK: &[u8] = include_bytes!("../../tests/fixtures/fonts/han-kerning/NotoSansCJKjp-han14.otf");
const ADJUSTED: &str = r#"textLength="23.5" lengthAdjust="spacingAndGlyphs""#;

#[test]
fn fixed_advances_preserve_offsets_across_runs_and_scale_only_the_delta() {
    let face = FontRef::new(CJK).expect("Noto Sans CJK JP");
    let id = u16::try_from(face.charmap().map('あ').expect("full width glyph").to_u32())
        .expect("glyph index");
    for scale in [1.0, 2.0] {
        let mut advances = Advances {
            size: 11.75,
            scale,
            correction: 0.0,
        };
        let mut points = [
            Point::new(158.125, 14.0),
            Point::new(169.875, 13.0),
            Point::new(181.5, 14.0),
        ];
        advances
            .apply(face.clone(), &[id, id], &mut points[..2])
            .expect("first run");
        advances
            .apply(face.clone(), &[id], &mut points[2..])
            .expect("second run");
        // Notoの全角は1000単位。11.75pxではSkiaの16.16の送りが1単位短い。
        let unit = scale / 65_536.0;
        assert_eq!(points[0], Point::new(158.125, 14.0));
        assert_eq!(points[1], Point::new(169.875 - unit, 13.0));
        assert_eq!(points[2], Point::new(181.5 - 2.0 * unit, 14.0));
    }
}

#[test]
fn only_continuous_length_adjusted_text_uses_the_same_origin() {
    let tree = text_tree(ADJUSTED).expect("label");
    let text = text_node(&tree).expect("label text");
    let span = font::spans(text)
        .and_then(|mut spans| spans.next())
        .expect("label span");
    let paint = LinuxLcdText::new(tree.fontdb())
        .prepare_span(span, text, text.flattened().transform())
        .expect("adjusted run");
    assert_eq!(paint.runs[0].points.len(), 2);
    for tree in [
        text_tree(""),
        text_tree(r#"textLength="24" lengthAdjust="spacing""#),
        text_tree(&format!(r#"{ADJUSTED} dx="0 1""#)),
        text_tree_with_body(ADJUSTED, r#"A<tspan y="25">V</tspan>"#),
    ] {
        let tree = tree.expect("authored positions");
        let text = text_node(&tree).expect("positioned label");
        assert!(Advances::for_text(text, 16.0, 1.0).is_none());
    }
}
