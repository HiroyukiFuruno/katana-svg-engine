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

#[test]
fn initial_family_retains_platform_default_outside_japanese() {
    for language in ["en", "zh-Hans", "ko", "de"] {
        assert_eq!(
            SvgRasterizeOps::initial_html_font_family(Some(language)),
            SvgRasterizeOps::resolve_html_font_family(None, Some(language)),
        );
    }
}

#[test]
fn html_measurement_public_routes_use_the_real_svg_owner() {
    let style = HtmlFontStyle {
        family: "Noto Sans",
        size: 16.0,
        weight: 400,
        italic: false,
        #[cfg(target_os = "macos")]
        language: None,
    };
    let _ = SvgRasterizeOps::html_control_arial_family();
    let _ = SvgRasterizeOps::resolve_html_font_family(Some("sans-serif"), Some("ja"));
    let _ = SvgRasterizeOps::localized_html_sans_serif("ja");
    let _ = SvgRasterizeOps::localized_html_font_family("sans-serif", "Noto Sans");
    assert_eq!(
        SvgRasterizeOps::html_line_metrics_for_style("fixture", style),
        SvgRasterizeOps::html_line_metrics(
            "fixture",
            style.family,
            style.size,
            style.weight,
            false
        )
    );
    let _ = SvgRasterizeOps::html_text_baseline_for_text(
        "fixture日本語",
        style.family,
        style.size,
        style.weight,
        style.italic,
        20.0,
        false,
    );
    let _ = SvgRasterizeOps::html_line_metrics(
        "fixture日本語",
        style.family,
        style.size,
        style.weight,
        style.italic,
    );
    let _ = SvgRasterizeOps::shape_html_paint_dx(
        "fixture",
        style,
        None,
        super::super::TextSpacingTrim::Normal,
    );
    let _ = SvgRasterizeOps::html_input_character_metrics(
        style.family,
        style.size,
        style.weight,
        style.italic,
    );
    let _ = SvgRasterizeOps::html_text_font_runs(
        "fixture日本語",
        style.family,
        style.weight,
        style.italic,
    );
}

#[cfg(target_os = "macos")]
#[test]
fn html_measurement_api_matches_the_fixed_real_font_contract() {
    let family = "-apple-system, BlinkMacSystemFont, Hiragino Sans, sans-serif";
    let baseline = SvgRasterizeOps::html_text_baseline_for_text(
        "fixture日本語",
        family,
        13.0,
        400,
        false,
        20.0,
        true,
    )
    .expect("system font baseline");
    assert_eq!(baseline, 14.0);

    let (ascent, descent) =
        SvgRasterizeOps::html_line_metrics("fixture日本語", family, 13.0, 400, false)
            .expect("system font line metrics");
    assert_eq!(ascent + descent, 20.0);

    let control_family = SvgRasterizeOps::html_control_arial_family();
    assert!(!control_family.is_empty());
    let input_metrics =
        SvgRasterizeOps::html_input_character_metrics(control_family, 13.333333, 400, false)
            .expect("control font input metrics");
    assert_eq!(input_metrics.width_for_size(20), 145.0);
}
