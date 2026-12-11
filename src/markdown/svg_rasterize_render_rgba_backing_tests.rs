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
