use super::super::{LinuxLcdText, TextRasterizer, font, tests::text_tree_with_body};
use resvg::usvg;
use std::sync::Arc;
use tiny_skia::{Color, Pixmap, Transform};

const AMIRI: &[u8] =
    include_bytes!("../../tests/svg-engine-fixtures/upstream/resvg/tests/fonts/Amiri-Regular.ttf");

#[test]
fn a_positioned_initial_mark_does_not_move_the_underline() -> Result<(), String> {
    let mut database = usvg::fontdb::Database::new();
    database.load_font_data(AMIRI.to_vec());
    let options = usvg::Options {
        fontdb: Arc::new(database),
        ..Default::default()
    };
    let tree = usvg::Tree::from_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="64">
        <text x="16" y="32" font-family="Amiri" font-size="24" text-decoration="underline">اِ</text></svg>"#,
        &options,
    ).map_err(|error| error.to_string())?;
    let Some(usvg::Node::Text(text)) = tree.root().children().first() else {
        return Err("missing text".into());
    };
    let span = font::spans(text)
        .and_then(|mut spans| spans.next())
        .ok_or("span")?;
    let [mark, letter] = span.0.positioned_glyphs.as_slice() else {
        return Err("expected Arabic mark and letter".into());
    };
    assert_ne!(mark.transform().ty, letter.transform().ty);
    assert_eq!(letter.transform().ty, 32.0);
    let renderer = LinuxLcdText::new(tree.fontdb());
    let prepared = renderer
        .prepare_span(span, text, text.flattened().transform())
        .ok_or("run")?;
    assert_eq!(prepared.underline.ok_or("underline")?.rect.top, 34.0);
    let multi = usvg::Tree::from_str(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="96" height="64">
        <text x="16" y="16" font-family="Amiri">ا<tspan y="32">ا</tspan></text></svg>"#,
        &options,
    )
    .map_err(|error| error.to_string())?;
    let Some(usvg::Node::Text(rows)) = multi.root().children().first() else {
        return Err("missing lines".into());
    };
    assert_eq!(rows.chunks().len(), 2);
    assert!(super::underline_baseline(rows).is_none());
    Ok(())
}

#[test]
fn shifted_underlines_defer_before_any_glyph_is_drawn() -> Result<(), String> {
    for shift in [
        r#"dy="3""#,
        r#"baseline-shift="super""#,
        r#"dominant-baseline="central""#,
    ] {
        let tree = text_tree_with_body(
            r#"text-decoration="underline""#,
            &format!(r#"<tspan {shift}>AV</tspan>"#),
        )?;
        let Some(usvg::Node::Text(text)) = tree.root().children().first() else {
            return Err("missing text".into());
        };
        assert!(super::underline_baseline(text).is_none(), "{shift}");
        let render = LinuxLcdText::new(tree.fontdb());
        let mut canvas = Pixmap::new(64, 32).ok_or("canvas")?;
        canvas.fill(Color::WHITE);
        assert!(
            !render.render(text, Transform::identity(), &mut canvas.as_mut())?,
            "{shift}"
        );
        assert!(canvas.pixels().iter().all(|pixel| pixel.red() == 255));
    }
    Ok(())
}
