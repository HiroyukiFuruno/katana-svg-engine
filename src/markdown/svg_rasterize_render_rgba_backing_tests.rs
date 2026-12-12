use super::{take, with_reusable_rgba};

fn assert_zeroed_pixmap(pixmap: &tiny_skia::Pixmap, width: u32, height: u32, backing: *const u8) {
    assert_eq!(pixmap.width(), width);
    assert_eq!(pixmap.height(), height);
    assert_eq!(pixmap.data().as_ptr(), backing);
    assert!(pixmap.data().iter().all(|byte| *byte == 0));
}

#[test]
fn reusable_rgba_takes_matching_zeroed_prefix_once() -> Result<(), &'static str> {
    let pixels = vec![0xa5; 20];
    let backing = pixels.as_ptr();
    with_reusable_rgba(2, 2, pixels, || -> Result<(), &'static str> {
        let pixmap = take(2, 2).ok_or("matching RGBA backing missing")?;
        assert_zeroed_pixmap(&pixmap, 2, 2, backing);
        assert!(take(2, 2).is_none());
        Ok(())
    })?;
    assert!(take(2, 2).is_none());
    Ok(())
}

#[test]
fn reusable_rgba_rejects_insufficient_capacity() {
    let pixels = Vec::new();
    with_reusable_rgba(2, 2, pixels, || {
        assert!(take(2, 2).is_none());
    });
    assert!(take(2, 2).is_none());
}

#[test]
fn reusable_rgba_keeps_backing_after_wrong_dimensions() -> Result<(), &'static str> {
    let pixels = vec![0xa5; 16];
    with_reusable_rgba(2, 2, pixels, || {
        assert!(take(1, 1).is_none());
        let pixmap = take(2, 2).ok_or("matching dimensions did not remain available")?;
        assert!(pixmap.data().iter().all(|byte| *byte == 0));
        Ok(())
    })
}

#[test]
fn reusable_rgba_nested_scope_restores_the_parent_backing() -> Result<(), &'static str> {
    let outer = vec![0xa5; 16];
    let outer_backing = outer.as_ptr();
    let inner = vec![0x5a; 4];
    let inner_backing = inner.as_ptr();
    with_reusable_rgba(2, 2, outer, || {
        with_reusable_rgba(1, 1, inner, || -> Result<(), &'static str> {
            let pixmap = take(1, 1).ok_or("nested RGBA backing missing")?;
            assert_zeroed_pixmap(&pixmap, 1, 1, inner_backing);
            Ok(())
        })?;
        let pixmap = take(2, 2).ok_or("parent RGBA backing was consumed")?;
        assert_zeroed_pixmap(&pixmap, 2, 2, outer_backing);
        Ok(())
    })
}

#[test]
fn reusable_rgba_scope_does_not_leak_after_early_return() {
    let pixels = vec![0xa5; 16];
    let result = with_reusable_rgba(2, 2, pixels, || Err::<(), _>("stop inside reusable scope"));
    assert_eq!(result, Err("stop inside reusable scope"));
    assert!(take(2, 2).is_none());
}

#[test]
fn reusable_html_raster_keeps_the_same_pixels_and_reuses_storage() -> Result<(), String> {
    use super::{GeneratedClipProvenance, GeneratedHtmlTextProvenance, SvgRasterizeOps};

    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="1" height="1" fill="red"/></svg>"#;
    let provenance = GeneratedClipProvenance::default();
    let text = GeneratedHtmlTextProvenance::default();
    let expected =
        SvgRasterizeOps::rasterize_html_svg_with_text_provenance(svg, 1.0, &provenance, &text)
            .map_err(|error| error.to_string())?;
    let pixels = vec![0xa5; 20];
    let backing = pixels.as_ptr();
    let observed = SvgRasterizeOps::rasterize_html_svg_reusing_rgba(
        svg,
        1.0,
        &provenance,
        &text,
        (2, 2),
        pixels,
    )
    .map_err(|error| error.to_string())?;
    assert_eq!(observed.rgba, expected.rgba);
    assert_eq!(observed.rgba.as_ptr(), backing);
    assert_eq!((observed.width, observed.height), (2, 2));
    Ok(())
}

#[test]
fn preserving_backing_retains_published_pixels_on_parse_failure() {
    let original = vec![0xa5; 16];
    let pointer = original.as_ptr();
    let (result, retained) = super::SvgRasterizeOps::rasterize_html_svg_preserving_backing(
        "<invalid>",
        1.0,
        &super::GeneratedClipProvenance::default(),
        &super::GeneratedHtmlTextProvenance::default(),
        (2, 2),
        original,
    );
    assert!(result.is_err());
    assert_eq!(retained.as_ref().map(|bytes| bytes.as_ptr()), Some(pointer));
    assert_eq!(retained, Some(vec![0xa5; 16]));
}

#[test]
fn preserving_backing_commits_infallible_render_byte_for_byte() -> Result<(), String> {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="1" height="1" fill="red"/></svg>"#;
    let tree =
        resvg::usvg::Tree::from_str(svg, &Default::default()).map_err(|error| error.to_string())?;
    let raster = super::super::RasterTarget::new(tree.size(), 1.0);
    let provenance = super::GeneratedClipProvenance::default();
    let expected = raster
        .render(&tree, svg, &provenance)
        .map_err(|error| error.to_string())?;
    let original = vec![0xa5; 16];
    let pointer = original.as_ptr();
    let (direct, retained) =
        super::with_preserved_rgba((2, 2), original, || raster.render(&tree, svg, &provenance));
    let direct = direct.map_err(|error| error.to_string())?;
    assert!(retained.is_none());
    assert_eq!(direct.data().as_ptr(), pointer);
    assert_eq!(direct.data(), expected.data());
    Ok(())
}

#[test]
fn preserving_backing_never_enters_the_fallible_paint_path() {
    let original = vec![0xa5; 16];
    let pointer = original.as_ptr();
    let (result, retained) =
        super::with_preserved_rgba((2, 2), original, || super::take_for_path(2, 2, false));
    assert!(result.is_none());
    assert_eq!(retained.as_ref().map(|bytes| bytes.as_ptr()), Some(pointer));
    assert_eq!(retained, Some(vec![0xa5; 16]));
}

#[test]
fn preserving_backing_does_not_resize_published_bytes_as_preflight() {
    let mut original = Vec::with_capacity(16);
    original.extend_from_slice(&[0xa5; 12]);
    let pointer = original.as_ptr();
    let (result, retained) =
        super::with_preserved_rgba((2, 2), original, || super::take_for_path(2, 2, true));
    assert!(result.is_none());
    assert_eq!(retained.as_ref().map(|bytes| bytes.as_ptr()), Some(pointer));
    assert_eq!(retained, Some(vec![0xa5; 12]));
}

#[rstest::rstest]
#[case::different_size((3, 3))]
#[case::zero_width((0, 3))]
fn preserving_backing_retains_pixels_on_incompatible_dimensions(#[case] viewport: (u32, u32)) {
    let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2"><rect width="1" height="1" fill="red"/></svg>"#;
    let original = vec![0x5a; 36];
    let pointer = original.as_ptr();
    let (result, retained) = super::SvgRasterizeOps::rasterize_html_svg_preserving_backing(
        svg,
        1.0,
        &super::GeneratedClipProvenance::default(),
        &super::GeneratedHtmlTextProvenance::default(),
        viewport,
        original,
    );
    assert_eq!(
        result.map(|raster| (raster.width, raster.height)).ok(),
        Some((2, 2))
    );
    assert_eq!(retained.as_ref().map(|bytes| bytes.as_ptr()), Some(pointer));
    assert_eq!(retained, Some(vec![0x5a; 36]));
}
