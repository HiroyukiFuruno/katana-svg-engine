use super::{LinuxLcdText, TextRasterizer};
use crate::markdown::svg_rasterize::font_file_fixture::FONT_BYTES;
use resvg::usvg::{self, fontdb};
use std::sync::Arc;
use tiny_skia::{Color, Pixmap, Transform};

#[test]
fn regular_face_synthesizes_bold_for_body_and_heading() -> Result<(), String> {
    let draw = |weight, scale: u32, extra: &str| -> Result<_, String> {
        let tree = text_tree(&format!(r#"font-weight="{weight}" {extra}"#))?;
        let Some(usvg::Node::Text(text)) = tree.root().children().first() else {
            return Err("missing test text".into());
        };
        let mut canvas = Pixmap::new(64 * scale, 32 * scale).ok_or("missing test canvas")?;
        canvas.fill(Color::WHITE);
        let renderer = LinuxLcdText::new(tree.fontdb());
        let span = super::font::spans(text)
            .and_then(|mut spans| spans.next())
            .ok_or("missing span")?;
        let paint = renderer
            .prepare_span(span, text, text.flattened().transform())
            .ok_or("missing paint")?;
        let run = paint.runs.first().ok_or("missing glyph run")?;
        assert_eq!(
            run.font.is_embolden(),
            weight == 700,
            "{:?}",
            span.0.variations
        );
        let transform = Transform::from_scale(scale as f32, scale as f32);
        assert!(renderer.render(text, transform, &mut canvas.as_mut())?);
        let ink: u32 = canvas
            .pixels()
            .iter()
            .map(|px| u32::from(255 - px.red()))
            .sum();
        Ok(ink)
    };
    let body = (draw(700, 1, "")?, draw(400, 1, "")?);
    let heading = (draw(700, 2, "")?, draw(400, 2, "")?);
    assert_eq!(
        draw(400, 1, r#"font-variation-settings="'wght' 700""#)?,
        body.1
    );
    assert_eq!(
        draw(700, 1, r#"font-variation-settings="'wght' 400""#)?,
        body.0
    );
    // 合成の有無に加え、Linuxでは本文と見出しの濃度を実画素で確認する。
    assert_ne!(body.0, body.1);
    #[cfg(target_os = "linux")]
    assert!(body.0 > body.1, "16px={body:?}");
    assert!(heading.0 > heading.1, "32px={heading:?}");
    Ok(())
}

#[test]
fn html_lcd_text_requires_opaque_pixels() -> Result<(), String> {
    let tree = text_tree("")?;
    let Some(usvg::Node::Text(text)) = tree.root().children().first() else {
        return Err("missing test text".into());
    };
    let render = LinuxLcdText::new(tree.fontdb());
    let mut canvas = Pixmap::new(64, 32).ok_or("missing test canvas")?;
    assert!(!render.render(text, Transform::identity(), &mut canvas.as_mut())?);
    canvas.fill(Color::WHITE);
    assert_supported_text(&render, text, &mut canvas);
    assert!(render.render(text, Transform::identity(), &mut canvas.as_mut())?);
    assert!(canvas.pixels().iter().any(|pixel| pixel.red() < 200));
    assert!(canvas.pixels().iter().all(|pixel| pixel.alpha() == 255));
    #[cfg(target_os = "linux")]
    assert!(
        canvas
            .pixels()
            .iter()
            .any(|pixel| pixel.red() != pixel.blue())
    );
    Ok(())
}

#[test]
fn html_lcd_text_preserves_nonuniform_glyph_scaling() -> Result<(), String> {
    let tree = text_tree(r#"textLength="48" lengthAdjust="spacingAndGlyphs""#)?;
    let Some(usvg::Node::Text(text)) = tree.root().children().first() else {
        return Err("missing test text".into());
    };
    assert!(
        text.layouted()
            .iter()
            .flat_map(|span| &span.positioned_glyphs)
            .map(|glyph| glyph.transform())
            .any(|transform| transform.sx != transform.sy)
    );

    let mut canvas = Pixmap::new(64, 32).ok_or("missing test canvas")?;
    canvas.fill(Color::WHITE);
    let renderer = LinuxLcdText::new(tree.fontdb());
    assert!(renderer.render(text, Transform::identity(), &mut canvas.as_mut())?);
    assert!(canvas.pixels().iter().any(|pixel| pixel.red() < 200));
    Ok(())
}

#[test]
fn html_lcd_text_rejects_unrepresentable_glyph_scaling() {
    for transform in [
        Transform::from_scale(f32::MAX, f32::MIN_POSITIVE),
        Transform::from_scale(f32::MIN_POSITIVE, f32::MAX),
    ] {
        assert!(super::glyph_horizontal_scale(transform).is_none());
    }
}

#[test]
fn html_lcd_text_leaves_unsupported_or_offscreen_text_to_resvg() -> Result<(), String> {
    let mut canvas = Pixmap::new(64, 32).ok_or("missing test canvas")?;
    canvas.fill(Color::WHITE);
    for (attributes, transform) in [
        ("", Transform::from_translate(64.0, 0.0)),
        ("", Transform::from_scale(1.0, 2.0)),
        (r#"rotate="10""#, Transform::identity()),
        (r#"fill="url(#shade)""#, Transform::identity()),
        (r#"fill-opacity="0.5""#, Transform::identity()),
        (r#"stroke="black""#, Transform::identity()),
        (r#"text-decoration="overline""#, Transform::identity()),
        (r#"text-decoration="line-through""#, Transform::identity()),
    ] {
        let tree = text_tree(attributes)?;
        let Some(usvg::Node::Text(text)) = tree.root().children().first() else {
            return Err("missing test text".into());
        };
        let render = LinuxLcdText::new(tree.fontdb());
        assert!(!render.render(text, transform, &mut canvas.as_mut())?);
    }
    assert!(canvas.pixels().iter().all(|pixel| pixel.red() == 255));
    Ok(())
}

#[test]
fn html_lcd_text_loads_the_selected_font_file() -> Result<(), String> {
    let font_file =
        tempfile::NamedTempFile::with_suffix(".ttf").map_err(|error| error.to_string())?;
    std::fs::write(font_file.path(), FONT_BYTES).map_err(|error| error.to_string())?;
    let mut database = fontdb::Database::new();
    database
        .load_font_file(font_file.path())
        .map_err(|error| error.to_string())?;
    let face = database.faces().next().ok_or("missing test font face")?;
    assert!(matches!(face.source, fontdb::Source::File(_)));
    assert!(LinuxLcdText::new(&database).face(face.id).is_some());
    Ok(())
}

pub(super) fn text_node(tree: &usvg::Tree) -> Option<&usvg::Text> {
    tree.root().children().iter().find_map(|node| match node {
        usvg::Node::Text(text) => Some(text.as_ref()),
        _ => None,
    })
}

pub(super) fn text_tree(attributes: &str) -> Result<usvg::Tree, String> {
    text_tree_with_body(attributes, "AV")
}

pub(super) fn text_tree_with_body(attributes: &str, body: &str) -> Result<usvg::Tree, String> {
    let mut database = fontdb::Database::new();
    database.load_font_data(FONT_BYTES.to_vec());
    let options = usvg::Options {
        fontdb: Arc::new(database),
        ..Default::default()
    };
    let svg = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="32">
        <defs><linearGradient id="shade"><stop stop-color="black"/><stop offset="1" stop-color="white"/></linearGradient></defs>
        <text font-family="Noto Sans" x="5" y="20" font-size="16" {attributes}>{body}</text></svg>"##
    );
    usvg::Tree::from_str(&svg, &options).map_err(|error| error.to_string())
}

fn assert_supported_text(render: &LinuxLcdText<'_>, text: &usvg::Text, canvas: &mut Pixmap) {
    let map = text.flattened().transform();
    assert!(super::axis_aligned(map), "text transform {map:?}");
    assert!(super::surface::opaque_bounds(text, map, &canvas.as_mut()).is_some());
    for span in text.layouted() {
        assert!(super::span_paint(span).is_some(), "span paint {span:?}");
        for glyph in &span.positioned_glyphs {
            assert!(super::axis_aligned(glyph.transform()), "glyph {glyph:?}");
            assert!(render.face(glyph.font).is_some(), "face {:?}", glyph.font);
        }
    }
}
