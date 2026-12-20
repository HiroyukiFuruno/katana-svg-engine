use super::{CBDT_FONT, TestResult, bitmap_options, render_clip_fixture, usvg};

#[test]
fn bitmap_text_in_clip_does_not_expand_the_vector_clip_region() -> TestResult<()> {
    let options = bitmap_options(CBDT_FONT)?;
    let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
      <defs><clipPath id="clip"><rect x="1" y="1" width="4" height="4"/>
      <text x="12" y="24" font-size="16">😀</text></clipPath></defs>
      <rect width="32" height="32" fill="blue" clip-path="url(#clip)"/></svg>"##;
    let tree = usvg::Tree::from_str(source, &options).map_err(|error| error.to_string())?;
    let clip = tree.clip_paths().first().ok_or("clip path missing")?;
    assert!(
        contains_bitmap(clip.root()),
        "clip fixture did not produce a bitmap"
    );
    let actual = render_clip_fixture(&tree)?;
    let expected = render_clip_fixture(
        &usvg::Tree::from_str(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="32">
          <rect x="1" y="1" width="4" height="4" fill="blue"/></svg>"#,
            &options,
        )
        .map_err(|error| error.to_string())?,
    )?;
    assert_eq!(actual.data(), expected.data());
    assert_bitmap_clip_roundtrip(&tree, &options, &expected)
}

fn assert_bitmap_clip_roundtrip(
    tree: &usvg::Tree,
    parser: &usvg::Options<'_>,
    expected: &tiny_skia::Pixmap,
) -> TestResult<()> {
    for preserve_text in [false, true] {
        let serialized = tree.to_string(&usvg::WriteOptions {
            preserve_text,
            ..usvg::WriteOptions::default()
        });
        assert_eq!(serialized.contains('😀'), preserve_text);
        let reparsed =
            usvg::Tree::from_str(&serialized, parser).map_err(|error| error.to_string())?;
        assert_eq!(render_clip_fixture(&reparsed)?.data(), expected.data());
    }
    Ok(())
}

fn contains_bitmap(group: &usvg::Group) -> bool {
    group.children().iter().any(|node| match node {
        usvg::Node::Image(image) => matches!(image.kind(), usvg::ImageKind::PNG(_)),
        usvg::Node::Text(text) => contains_bitmap(text.flattened()),
        usvg::Node::Group(group) => contains_bitmap(group),
        usvg::Node::Path(_) => false,
    })
}
