use super::{ACTIVE, Capture, MODE, Mode, PASSIVE_AUDIT, ROUTE, SourceRoute};
use std::cell::Cell;

struct Restore {
    route: Option<SourceRoute>,
    mode: Mode,
    passive_audit: bool,
    capture: Option<Capture>,
}
impl Drop for Restore {
    fn drop(&mut self) {
        ROUTE.with(|value| value.set(self.route));
        MODE.with(|value| value.set(self.mode));
        PASSIVE_AUDIT.with(|value| value.set(self.passive_audit));
        ACTIVE.with(|value| {
            value.replace(self.capture.take());
        });
    }
}
pub fn with_route<T>(
    route: SourceRoute,
    mode: Mode,
    operation: impl FnOnce() -> T,
) -> (T, Capture) {
    let old_route = ROUTE.with(|value| value.replace(Some(route)));
    let old_mode = MODE.with(|value| value.replace(mode));
    let old_passive_audit = PASSIVE_AUDIT.with(Cell::get);
    let old_capture = ACTIVE.with(|value| value.replace(Some(Capture::default())));
    let restore = Restore {
        route: old_route,
        mode: old_mode,
        passive_audit: old_passive_audit,
        capture: old_capture,
    };
    let result = operation();
    let capture = ACTIVE.with(|value| match value.borrow().as_ref() {
        Some(capture) => capture.clone(),
        None => Capture {
            errors: vec!["diagnostic scope missing after operation".into()],
            ..Capture::default()
        },
    });
    drop(restore);
    (result, capture)
}
pub(in super::super) fn active() -> bool {
    ROUTE.with(|value| value.get().is_some())
}

pub(in super::super) fn with_actual_route<T>(operation: impl FnOnce() -> T) -> (T, Capture) {
    let old_route = ROUTE.with(|value| value.replace(None));
    let old_mode = MODE.with(|value| value.replace(Mode::Audit));
    let old_passive_audit = PASSIVE_AUDIT.with(|value| value.replace(true));
    let old_capture = ACTIVE.with(|value| value.replace(Some(Capture::default())));
    let restore = Restore {
        route: old_route,
        mode: old_mode,
        passive_audit: old_passive_audit,
        capture: old_capture,
    };
    let result = operation();
    let capture = ACTIVE.with(|value| {
        value.borrow().as_ref().cloned().unwrap_or_else(|| Capture {
            errors: vec!["actual font audit scope missing after operation".into()],
            ..Capture::default()
        })
    });
    drop(restore);
    (result, capture)
}

pub(super) fn actual_audit_json(capture: &Capture) -> Result<serde_json::Value, serde_json::Error> {
    let faces = serde_json::to_value(&capture.faces)?;
    let errors = serde_json::to_value(&capture.errors)?;
    let final_glyph_trees = serde_json::to_value(&capture.final_glyph_trees)?;
    let final_glyph_errors = serde_json::to_value(&capture.final_glyph_errors)?;
    Ok(serde_json::json!({
        "faces": faces,
        "errors": errors,
        "dropped": capture.dropped,
        "route": "actual-current-route",
        "finalGlyphTrees": final_glyph_trees,
        "finalGlyphErrors": final_glyph_errors,
        "finalGlyphDropped": capture.final_glyph_dropped,
        "finalGlyphPaintCalls": capture.final_glyph_paint_calls,
        "htmlFontMarkups": capture.html_font_markups,
        "htmlFontMarkupsDropped": capture.html_font_markups_dropped,
        "renderDispatches": capture.render_dispatches,
        "pathCustomHits": capture.path_custom_hits,
        "pathFallbackHits": capture.path_fallback_hits,
        "pathPaints": capture.path_paints,
        "pathPaintsDropped": capture.path_paints_dropped,
    }))
}
