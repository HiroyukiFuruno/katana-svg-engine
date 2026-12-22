use super::{SvgRasterizeOps, TextSpacingTrim, text_shaping};

#[derive(Clone, Copy)]
pub struct HtmlFontStyle<'a> {
    pub family: &'a str,
    pub size: f32,
    pub weight: u16,
    pub italic: bool,
    #[cfg(target_os = "macos")]
    pub language: Option<&'a str>,
}

pub struct HtmlPaintFontRun {
    pub family: String,
    pub text: String,
    pub variations: Vec<resvg::usvg::FontVariation>,
}

impl HtmlPaintFontRun {
    pub fn plain(family: String, text: String) -> Self {
        Self {
            family,
            text,
            variations: Vec::new(),
        }
    }
}

impl SvgRasterizeOps {
    pub fn html_text_paint_runs(
        text: &str,
        style: HtmlFontStyle<'_>,
    ) -> Option<Vec<HtmlPaintFontRun>> {
        #[cfg(target_os = "macos")]
        if let Some(plan) = text_shaping::NativeHtmlRunPlan::build(text, style) {
            return plan.paint_runs();
        }
        text_shaping::font_runs::html_text_paint_runs(
            text,
            style.family,
            style.weight,
            style.italic,
        )
    }

    #[cfg(target_os = "macos")]
    pub fn native_html_text_advance(
        text: &str,
        style: HtmlFontStyle<'_>,
        letter_spacing: f32,
        features: Option<&str>,
        trim: TextSpacingTrim,
    ) -> Option<f32> {
        let plan = text_shaping::NativeHtmlRunPlan::build(text, style)?;
        let shape =
            text_shaping::FontShape::new(style.size, style.weight, style.italic).with_trim(trim);
        let spacing = text.chars().count().saturating_sub(1) as f32 * letter_spacing;
        plan.advance(shape, features)
            .map(|advance| advance + spacing)
    }

    pub fn html_control_arial_family() -> &'static str {
        use super::font::platform::{PlatformFontStrategy, font_platform};

        font_platform().control_arial_family()
    }

    /// 明示指定のない本文に使う描画用の書体名。CSSの計算値には使用しない。
    pub fn initial_html_font_family(language: Option<&str>) -> Option<String> {
        use super::font::platform::{PlatformFontStrategy, font_platform};
        font_platform().initial_html_family(language)
    }

    /// family が None の場合はブラウザーの初期書体。戻り値が None なら元の指定を使う。
    pub fn resolve_html_font_family(
        family: Option<&str>,
        language: Option<&str>,
    ) -> Option<String> {
        use super::font::platform::{PlatformFontStrategy, font_platform};
        font_platform().resolve_html_family(family, language)
    }

    pub fn localized_html_sans_serif(language: &str) -> Option<&'static str> {
        use super::font::platform::{PlatformFontStrategy, font_platform};

        font_platform().localized_sans_serif(language)
    }

    pub fn localized_html_font_family(family: &str, sans_serif: &str) -> Option<String> {
        super::font::platform::localized_font_family(family, sans_serif)
    }

    pub fn html_text_baseline_for_text(
        text: &str,
        family: &str,
        size: f32,
        weight: u16,
        italic: bool,
        line_height: f32,
        normal_line_height: bool,
    ) -> Option<f32> {
        text_shaping::html_text_baseline_for_text(
            text,
            family,
            size,
            weight,
            italic,
            line_height,
            normal_line_height,
        )
    }
    /// 描画と同じ言語・書体の選択を使って、行の上端と下端までの距離を返す。
    pub fn html_line_metrics_for_style(text: &str, style: HtmlFontStyle<'_>) -> Option<(f32, f32)> {
        #[cfg(target_os = "macos")]
        if let Some(plan) = text_shaping::NativeHtmlRunPlan::build(text, style) {
            return plan.line_metrics(style.size);
        }
        Self::html_line_metrics(text, style.family, style.size, style.weight, style.italic)
    }

    pub fn html_line_metrics(
        text: &str,
        font_family: &str,
        font_size: f32,
        font_weight: u16,
        italic: bool,
    ) -> Option<(f32, f32)> {
        text_shaping::html_line_metrics(text, font_family, font_size, font_weight, italic)
    }
    pub fn shape_html_paint_dx(
        text: &str,
        style: HtmlFontStyle<'_>,
        font_feature_settings: Option<&str>,
        trim: TextSpacingTrim,
    ) -> Option<Vec<f32>> {
        #[cfg(target_os = "macos")]
        if let Some(plan) = text_shaping::NativeHtmlRunPlan::build(text, style) {
            let shape = text_shaping::FontShape::new(style.size, style.weight, style.italic)
                .with_trim(trim);
            return plan.dx(text.chars().count(), shape, font_feature_settings);
        }
        text_shaping::shaped_html_text_dx_with_trim(
            text,
            style.family,
            style.size,
            style.weight,
            style.italic,
            font_feature_settings,
            trim,
        )
    }

    pub fn effective_html_font_size(size: f32) -> f32 {
        text_shaping::effective_html_font_size(size)
    }

    pub fn html_input_character_metrics(
        family: &str,
        size: f32,
        weight: u16,
        italic: bool,
    ) -> Option<text_shaping::InputCharacterMetrics> {
        text_shaping::html_input_character_metrics(family, size, weight, italic)
    }

    #[cfg(any(test, feature = "test-support"))]
    pub fn html_text_font_runs(
        text: &str,
        font_family: &str,
        font_weight: u16,
        italic: bool,
    ) -> Option<Vec<(String, String)>> {
        text_shaping::html_text_font_runs(text, font_family, font_weight, italic)
    }
}

#[cfg(test)]
#[path = "svg_rasterize_html_measurement_tests.rs"]
mod tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "svg_rasterize_html_system_ui_tests.rs"]
mod system_ui_tests;
