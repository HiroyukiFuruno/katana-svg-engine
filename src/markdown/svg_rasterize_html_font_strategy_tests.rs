use super::{Database, Family, FontconfigFonts, PlatformFontStrategy, font_platform};
use std::collections::BTreeSet;
use std::ops::ControlFlow;

struct DefaultPlatform;

impl PlatformFontStrategy for DefaultPlatform {
    fn installed_paths(&self, _: &BTreeSet<&str>) -> BTreeSet<std::path::PathBuf> {
        BTreeSet::new()
    }
}

#[test]
fn default_platform_keeps_web_font_ascent() {
    const ASCENT: f32 = 8.0;
    const SIZE: f32 = 12.0;
    assert_eq!(
        DefaultPlatform.web_font_ascent("Example", ASCENT, SIZE),
        ASCENT
    );
}

#[test]
fn default_paint_family_uses_first_family_and_rejects_empty() -> Result<(), &'static str> {
    let mut database = Database::new();
    database.load_font_data(crate::markdown::svg_rasterize::font_file_fixture::FONT_BYTES.to_vec());
    let mut face = database
        .faces()
        .next()
        .ok_or("fixture face missing")?
        .clone();
    let expected = face.families.first().ok_or("family missing")?.0.clone();
    assert_eq!(DefaultPlatform.paint_family(&face), Some(expected));
    face.families.clear();
    assert_eq!(DefaultPlatform.paint_family(&face), None);
    Ok(())
}

#[test]
fn fontconfig_keeps_generic_system_alias_and_ordinary_face_selection() {
    let strategy = FontconfigFonts;
    assert_eq!(strategy.system_alias(), Family::SansSerif);
    assert_eq!(
        strategy.face_override(&Database::new(), "Arial", &[], 400, false),
        ControlFlow::Continue(())
    );
}

#[test]
fn fontconfig_uses_the_default_html_font_frame_scope() {
    let strategy = FontconfigFonts;
    let calls = std::cell::Cell::new(0);
    let result = strategy.with_html_font_frame(|| {
        calls.set(calls.get() + 1);
        "completed"
    });
    assert_eq!(result, "completed");
    assert_eq!(calls.get(), 1);
}

#[test]
fn default_platform_keeps_optional_families_unconfigured() {
    let strategy = DefaultPlatform;
    assert!(
        strategy
            .installed_paths(&BTreeSet::from(["Arial"]))
            .is_empty()
    );
    assert_eq!(strategy.installed_system_ui_family(), None);
    assert_eq!(strategy.cjk_fallback_family(), None);
    assert_eq!(strategy.html_sans_serif_family(), "Arial");
    assert_eq!(strategy.control_arial_family(), "Arial");
    assert_eq!(strategy.html_layout_font_size(13.5), 13.5);
    assert_eq!(strategy.compatible_named_family("Arial"), None);
    assert_eq!(strategy.localized_sans_serif("ja-JP"), None);
}

#[test]
fn selected_platform_owns_html_generic_sans_serif_family() {
    #[cfg(target_os = "macos")]
    let expected = "Helvetica";
    #[cfg(not(target_os = "macos"))]
    let expected = "Arial";
    assert_eq!(font_platform().html_sans_serif_family(), expected);
}

#[cfg(target_os = "linux")]
#[test]
fn linux_platform_discovers_real_cjk_fontconfig_paths() {
    let paths = font_platform().installed_paths(&BTreeSet::from(["Noto Sans CJK JP"]));
    assert!(
        !paths.is_empty(),
        "the Linux fontconfig fixture must be installed"
    );
    assert!(paths.iter().all(|path| path.is_file()));
}

#[test]
fn localized_sans_serif_replaces_generic_names_without_platform_aliases() {
    assert_eq!(
        super::localized_font_family("Arial, sans-serif", "Noto Sans JP"),
        Some("Arial, Noto Sans JP".to_owned())
    );
    assert_eq!(
        super::localized_font_family(
            "-apple-system, BlinkMacSystemFont, sans-serif",
            "Noto Sans JP"
        ),
        Some("Noto Sans JP".to_owned())
    );
    assert_eq!(super::localized_font_family("Arial", "Noto Sans JP"), None);
}
