use super::{HtmlFontStyle, SvgRasterizeOps};

#[test]
fn effective_html_font_size_uses_the_shared_blink_precision() {
    assert_eq!(SvgRasterizeOps::effective_html_font_size(13.339), 13.33);
    assert_eq!(SvgRasterizeOps::effective_html_font_size(16.0), 16.0);
}

#[test]
fn html_text_paint_runs_use_the_owner_font_measurement_route() -> Result<(), String> {
    let runs = SvgRasterizeOps::html_text_paint_runs(
        "Open linked page",
        HtmlFontStyle {
            family: "Arial",
            size: 16.0,
            weight: 400,
            italic: false,
            #[cfg(target_os = "macos")]
            language: None,
        },
    )
    .ok_or("Arial paint runs are unavailable")?;
    assert!(!runs.is_empty());
    assert!(
        runs.iter()
            .all(|run| !run.family.is_empty() && !run.text.is_empty())
    );
    Ok(())
}
