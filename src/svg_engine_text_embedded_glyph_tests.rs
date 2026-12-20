use super::{
    FlattenDatabaseExt, SBIX_FONT, SBIX_TEXT_SOURCE, SHARED_SVG_FONT, SVG_FONT, TestGlyph,
    TestResult, bitmap_options, fixture_database, fixture_glyph, render_clip_fixture, usvg,
};

#[test]
fn shared_svg_document_selects_the_requested_glyph_node() -> TestResult<()> {
    let (database, face) = fixture_database(SHARED_SVG_FONT)?;
    assert!(FlattenDatabaseExt::svg(database.as_ref(), face, usvg::GlyphId(0)).is_none());
    for (character, expected_id) in [('🌓', "glyph1"), ('🥳', "glyph2")] {
        let glyph = fixture_glyph(SHARED_SVG_FONT, TestGlyph::Character(character))?;
        let node = FlattenDatabaseExt::svg(database.as_ref(), face, glyph)
            .ok_or("shared SVG glyph missing")?;
        assert_eq!(node.id(), expected_id);
    }
    Ok(())
}

#[test]
fn shared_svg_font_rejects_a_missing_glyph_id_and_malformed_document() -> TestResult<()> {
    const ORIGINAL_ID: &[u8] = br#"id="glyph1""#;
    const UNKNOWN_ID: &[u8] = br#"id="glyphX""#;
    let mut matches = SHARED_SVG_FONT
        .windows(ORIGINAL_ID.len())
        .enumerate()
        .filter(|(_, bytes)| *bytes == ORIGINAL_ID);
    let (id_offset, _) = matches.next().ok_or("fixture glyph1 marker missing")?;
    assert!(matches.next().is_none());
    let mut missing = SHARED_SVG_FONT.to_vec();
    missing[id_offset..id_offset + ORIGINAL_ID.len()].copy_from_slice(UNKNOWN_ID);
    assert_shared_svg_rejection(&missing, Some("glyph2"))?;
    let mut malformed = SHARED_SVG_FONT.to_vec();
    let root_offset = malformed[..id_offset]
        .windows(b"<svg".len())
        .rposition(|bytes| bytes == b"<svg")
        .ok_or("fixture SVG root missing")?;
    malformed[root_offset] = b'!';
    assert_shared_svg_rejection(&malformed, None)
}

#[test]
fn svg_in_ot_emoji_flattens_and_renders_through_the_text_route() -> TestResult<()> {
    let options = bitmap_options(SVG_FONT)?;
    let source = r#"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64">
      <text id="emoji" x="4" y="48" font-size="40">😀</text>
    </svg>"#;
    let tree = usvg::Tree::from_str(source, &options)?;
    let Some(usvg::Node::Text(text)) = tree.node_by_id("emoji") else {
        return Err("SVG font text node missing".into());
    };
    let glyph = text
        .layouted()
        .iter()
        .flat_map(|span| span.positioned_glyphs.iter())
        .next()
        .ok_or("SVG font glyph was not shaped")?;
    assert!(FlattenDatabaseExt::svg(tree.fontdb().as_ref(), glyph.font, glyph.id).is_some());
    assert!(
        text.flattened()
            .children()
            .iter()
            .any(|node| matches!(node, usvg::Node::Group(_)))
    );

    let pixmap = render_clip_fixture(&tree)?;
    assert!(pixmap.pixels().iter().any(|pixel| pixel.alpha() != 0));
    Ok(())
}

#[test]
fn sbix_text_glyph_renders_through_the_layout_route() -> TestResult<()> {
    let options = bitmap_options(SBIX_FONT)?;
    let tree = usvg::Tree::from_str(SBIX_TEXT_SOURCE, &options)?;
    let pixmap = render_clip_fixture(&tree)?;
    assert!(pixmap.pixels().iter().any(|pixel| pixel.alpha() != 0));
    Ok(())
}

#[test]
fn sbix_zero_y_min_applies_the_platform_vertical_adjustment() -> TestResult<()> {
    let tree = usvg::Tree::from_str(SBIX_TEXT_SOURCE, &bitmap_options(SBIX_FONT)?)?;
    let Some(usvg::Node::Text(text)) = tree.node_by_id("sbix") else {
        return Err("SBIX font text node missing".into());
    };
    let glyph = text
        .layouted()
        .iter()
        .flat_map(|span| span.positioned_glyphs.iter())
        .next()
        .ok_or("SBIX font glyph was not shaped")?;
    let scale = glyph.transform().sx;
    let units_per_em = glyph.font_size() / scale;
    let zero = glyph.sbix_transform(0.0, 0.0, 0.0, 0.0, units_per_em, 0.0);
    let nonzero = glyph.sbix_transform(0.0, 0.0, 0.0, 1.0, units_per_em, 0.0);
    let expected_delta = 0.128 * glyph.font_size() + scale;
    assert!(((zero.ty - nonzero.ty) - expected_delta).abs() < 0.001);
    Ok(())
}

fn assert_shared_svg_rejection(bytes: &[u8], sibling: Option<&str>) -> TestResult<()> {
    let (database, face) = fixture_database(bytes)?;
    let requested = fixture_glyph(bytes, TestGlyph::Character('🌓'))?;
    assert!(FlattenDatabaseExt::svg(database.as_ref(), face, requested).is_none());
    let other = fixture_glyph(bytes, TestGlyph::Character('🥳'))?;
    let node = FlattenDatabaseExt::svg(database.as_ref(), face, other);
    assert_eq!(node.as_ref().map(usvg::Node::id), sibling);
    Ok(())
}
