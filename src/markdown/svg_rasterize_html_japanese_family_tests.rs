use crate::markdown::svg_rasterize::{HtmlFontStyle, SvgRasterizeOps as Renderer};

#[test]
fn missing_symbol_uses_native_fallback_in_both_paint_and_measurement() -> Result<(), String> {
    let size = 11.34;
    let family = "Helvetica Neue, Arial, Hiragino Kaku Gothic ProN, sans-serif";
    let sample = "▸";
    let width = |name| {
        Renderer::measure_html_text(sample, name, size, 400, false, 0.0, None)
            .map_err(|error| error.to_string())
    };
    let actual = width(family)?;
    assert!((actual - width("Lucida Grande")?).abs() < 0.01, "{actual}");
    assert!((actual - 6.015625).abs() < 0.02, "{actual}");
    let style = HtmlFontStyle {
        family,
        size,
        weight: 400,
        italic: false,
        language: Some("ja"),
    };
    let runs = Renderer::html_text_paint_runs(sample, style).ok_or("no paint runs")?;
    let run = runs.first().ok_or("no marker")?;
    assert_eq!(run.text, sample);
    assert_eq!(run.family, "Lucida Grande");
    assert_eq!(actual, width(&run.family)?);
    assert!((width("Apple Symbols")? - 5.359375).abs() < 0.02);
    Ok(())
}

#[test]
fn japanese_initial_and_authored_families_are_distinct() {
    for (css, expected) in [
        (None, Some("Hiragino Kaku Gothic ProN, sans-serif")),
        (Some("SERIF"), Some("Hiragino Mincho ProN, serif")),
        (
            Some("sans-serif"),
            Some("Hiragino Kaku Gothic ProN, sans-serif"),
        ),
        (Some("monospace"), Some("Osaka-Mono, monospace")),
        (Some("system-ui"), None),
        (Some("A Serif"), None),
        (
            Some("Arial, serif, monospace"),
            Some("Arial, Hiragino Mincho ProN, serif, Osaka-Mono, monospace"),
        ),
        (Some("Arial"), None),
        (Some("'monospace'"), None),
        (
            Some("Times, 'serif, extra', Monospace"),
            Some("Times, 'serif, extra', Osaka-Mono, monospace"),
        ),
    ] {
        let family = Renderer::resolve_html_font_family(css, Some("JA-jp"));
        assert_eq!(family.as_deref(), expected);
    }
}

#[test]
fn other_languages_do_not_apply_japanese_defaults() {
    for lang in ["en", "zh-Hans", "ko", "jax", ""] {
        for family in [None, Some("serif"), Some("sans-serif"), Some("monospace")] {
            assert_eq!(Renderer::resolve_html_font_family(family, Some(lang)), None);
        }
    }
    let expected = super::preferred_japanese().then_some(super::GOTHIC);
    assert_eq!(
        Renderer::resolve_html_font_family(None, None).as_deref(),
        expected
    );
}

#[test]
fn absent_monospace_does_not_introduce_a_face() {
    let mut database = resvg::usvg::fontdb::Database::new();
    super::identify_monospace(&mut database);
    assert_eq!(database.faces().count(), 0);
}

fn osaka_mono_available() -> bool {
    use objc2_core_foundation::{CFArray, CFRetained, CFString};
    use objc2_core_text::CTFontManagerCopyAvailablePostScriptNames;

    // 利用可否の確認で未導入のフォントを有効化すると、描画側の検査条件まで変わる。
    // SAFETY: このAPIが返す配列の各要素はPostScript名を表すCFString。
    let names: CFRetained<CFArray<CFString>> =
        unsafe { CFRetained::cast_unchecked(CTFontManagerCopyAvailablePostScriptNames()) };
    let expected = CFString::from_str("Osaka-Mono");
    (0..names.len())
        .filter_map(|index| names.get(index))
        .any(|name| *name == *expected)
}

#[test]
fn japanese_monospace_paints_with_the_measured_face() -> Result<(), String> {
    let family = Renderer::resolve_html_font_family(Some("monospace"), Some("ja"))
        .ok_or("missing family")?;
    let osaka = osaka_mono_available();
    let style = HtmlFontStyle {
        family: &family,
        size: 16.0,
        weight: 400,
        italic: false,
        language: Some("ja"),
    };
    let sample = "1234AaZz";
    let runs = Renderer::html_text_paint_runs(sample, style).ok_or("no paint run")?;
    let run = runs.first().ok_or("empty run")?;
    let measure = |text, family, size| {
        Renderer::measure_html_text(text, family, size, 400, false, 0.0, None)
            .map_err(|err| err.to_string())
    };
    let width = measure(sample, &family, 16.0)?;
    assert_eq!(run.text, sample);
    assert_eq!(width, measure(sample, &run.family, 16.0)?);
    if osaka {
        assert_eq!(run.family, "Osaka-Mono");
        assert_eq!(width, 64.0);
        let long = "a".repeat(42);
        let actual = measure(&long, &family, 11.76)?;
        assert!((actual - 246.96875).abs() < 0.02, "{actual}");
    } else {
        assert_eq!(width, measure(sample, "monospace", 16.0)?);
    }
    Ok(())
}
