use super::html_glyph;

pub struct GlyphPaintDiagnostic(html_glyph::PaintCaptureScope);

impl GlyphPaintDiagnostic {
    pub fn capture_all() -> Self {
        Self(html_glyph::PaintCaptureScope::enter())
    }

    pub fn report(&self) -> serde_json::Value {
        self.0.snapshot().report_value()
    }

    pub fn for_text(text: &str) -> Self {
        Self(html_glyph::PaintCaptureScope::enter_for_text(text))
    }

    pub fn for_svg_text(text: &str, id: &str) -> Self {
        Self(html_glyph::PaintCaptureScope::enter_for_svg_text(text, id))
    }

    pub fn for_svg_font(text: &str, id: &str, family: &str) -> Self {
        Self(html_glyph::PaintCaptureScope::enter_for_svg_font(
            text, id, family,
        ))
    }

    pub fn projection(&self) -> serde_json::Value {
        html_glyph::selected_projection(&self.0.snapshot())
    }

    pub fn route_projection(&self) -> serde_json::Value {
        html_glyph::selected_route_projection(&self.0.snapshot())
    }
}
