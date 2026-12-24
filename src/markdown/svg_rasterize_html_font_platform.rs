use crate::markdown::svg_rasterize::HtmlFontStyle;
use resvg::usvg::fontdb::{Database, FaceInfo, Family, ID};
#[cfg(not(target_os = "macos"))]
use resvg::usvg::fontdb::{Query, Style, Weight};
use std::{collections::BTreeSet, ops::ControlFlow, path::PathBuf};

#[path = "svg_rasterize_html_baseline_metrics.rs"]
mod baseline;
pub(in crate::markdown::svg_rasterize) use baseline::BaselineMetrics;
#[path = "svg_rasterize_html_font_platform_fontconfig.rs"]
mod fontconfig;
#[cfg(target_os = "macos")]
#[path = "svg_rasterize_html_japanese_family.rs"]
pub(in crate::markdown::svg_rasterize) mod japanese;
#[cfg(target_os = "macos")]
#[path = "svg_rasterize_text_native_html_paint_family.rs"]
mod paint_family;
use fontconfig::FontconfigFonts;
#[cfg(any(windows, target_os = "macos", target_os = "ios"))]
#[path = "svg_rasterize_html_font_platform_native.rs"]
mod native;
#[cfg(any(windows, target_os = "macos", target_os = "ios"))]
use native::NativeFonts;

#[cfg(target_os = "macos")]
pub(in crate::markdown::svg_rasterize) const INTERFACE_BOLD_WEIGHT: u16 = 700;

pub(in crate::markdown::svg_rasterize) trait PlatformFontStrategy {
    #[cfg(target_os = "macos")]
    fn html_system_ui_substitute(
        &self,
        _language: Option<&str>,
        _postscript: &str,
    ) -> Option<&'static str> {
        None
    }

    fn paint_family(&self, face: &FaceInfo) -> Option<String> {
        Some(face.families.first()?.0.clone())
    }

    fn paint_run_family(
        &self,
        face: &FaceInfo,
        _style: HtmlFontStyle<'_>,
        _text: &str,
    ) -> Option<String> {
        self.paint_family(face)
    }

    fn installed_paths(&self, families: &BTreeSet<&str>) -> BTreeSet<PathBuf>;

    fn with_temporary_font_objects<T>(&self, operation: impl FnOnce() -> T) -> T {
        operation()
    }

    fn with_html_font_frame<T>(&self, operation: impl FnOnce() -> T) -> T {
        self.with_temporary_font_objects(operation)
    }

    fn installed_system_ui_family(&self) -> Option<&'static str> {
        None
    }

    fn cjk_fallback_family(&self) -> Option<&'static str> {
        None
    }

    #[cfg(not(target_os = "macos"))]
    fn cjk_fallback_face(
        &self,
        database: &Database,
        character: char,
        weight: u16,
        style: Style,
    ) -> Option<ID> {
        if !super::super::request::is_cjk_character(character) {
            return None;
        }
        let family = self.cjk_fallback_family()?;
        database.query(&Query {
            families: &[Family::Name(family)],
            weight: Weight(weight),
            style,
            ..Query::default()
        })
    }

    fn system_alias(&self) -> Family<'static> {
        Family::SansSerif
    }

    fn html_sans_serif_family(&self) -> &'static str {
        "Arial"
    }

    fn control_arial_family(&self) -> &'static str {
        "Arial"
    }

    fn compatible_named_family(&self, _: &str) -> Option<&'static str> {
        None
    }

    fn localized_sans_serif(&self, _: &str) -> Option<&'static str> {
        None
    }

    fn initial_html_family(&self, language: Option<&str>) -> Option<String> {
        self.resolve_html_family(None, language)
    }

    fn resolve_html_family(&self, family: Option<&str>, language: Option<&str>) -> Option<String> {
        let localized = self.localized_sans_serif(language?)?;
        localized_font_family(family?, localized)
    }

    fn html_layout_font_size(&self, size: f32) -> f32 {
        size
    }

    fn web_font_ascent(&self, _: &str, ascent: f32, _: f32) -> f32 {
        ascent
    }

    fn registered_baseline(&self, _: &str, _: f32, _: f32) -> ControlFlow<Option<f32>> {
        ControlFlow::Continue(())
    }

    fn face_override(
        &self,
        _: &Database,
        _: &str,
        _: &[String],
        _: u16,
        _: bool,
    ) -> ControlFlow<Option<ID>> {
        ControlFlow::Continue(())
    }
}

pub(in crate::markdown::svg_rasterize) fn font_platform() -> impl PlatformFontStrategy {
    #[cfg(any(windows, target_os = "macos", target_os = "ios"))]
    let selected = NativeFonts;
    #[cfg(not(any(windows, target_os = "macos", target_os = "ios")))]
    let selected = FontconfigFonts;
    selected
}

pub(in crate::markdown::svg_rasterize) fn localized_font_family(
    family: &str,
    localized: &str,
) -> Option<String> {
    let is_generic = |name: &str| name.trim().eq_ignore_ascii_case("sans-serif");
    family.split(',').any(is_generic).then(|| {
        family
            .split(',')
            .map(str::trim)
            .filter(|name| {
                !matches!(
                    name.to_ascii_lowercase().as_str(),
                    "-apple-system" | "blinkmacsystemfont"
                )
            })
            .map(|name| if is_generic(name) { localized } else { name })
            .collect::<Vec<_>>()
            .join(", ")
    })
}

#[cfg(test)]
#[path = "svg_rasterize_html_font_strategy_tests.rs"]
mod tests;
