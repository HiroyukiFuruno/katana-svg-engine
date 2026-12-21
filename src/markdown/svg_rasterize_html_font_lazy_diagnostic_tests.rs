#[path = "svg_rasterize_html_font_lazy_diagnostic_api_tests.rs"]
mod api;
#[cfg(any(test, feature = "test-support"))]
#[path = "svg_rasterize_html_font_lazy_final_glyphs_tests.rs"]
mod final_glyphs;
#[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
#[path = "svg_rasterize_html_font_path_paint_diagnostic.rs"]
mod path_paint;
#[path = "svg_rasterize_html_font_lazy_diagnostic_routes.rs"]
mod routes;
#[path = "svg_rasterize_html_font_lazy_diagnostic_sources.rs"]
mod sources;
use resvg::usvg::fontdb::Database;
#[cfg(test)]
pub(super) use routes::validate_file_fixture_database;
pub(super) use routes::{file_fixture_database, record_selected_face, select_database};
pub(super) use sources::FaceSource;
use std::{
    cell::{Cell, RefCell},
    sync::Weak,
    time::Instant,
};

#[cfg(test)]
type TestRasterResult = Result<crate::markdown::svg_rasterize::RasterizedSvg, String>;
#[cfg(test)]
type TestAuditedRasterResult = Result<(TestRasterResult, serde_json::Value), String>;

const MAX_CAPTURED_RECORDS: usize = 512;
const CROP_RECT_COMPONENTS: usize = 4;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SourceRoute {
    File,
    SharedFile,
}
#[derive(Clone, Copy)]
pub enum Mode {
    Measure,
    Audit,
}
#[derive(Clone, Default)]
pub struct Capture {
    pending: Option<selection::Batch>,
    pub(super) stages: Vec<(&'static str, u128)>,
    pub(super) faces: Vec<FaceSource>,
    pub(super) database_owners: Vec<Weak<Database>>,
    pub(super) selected_database_owners: Vec<Weak<Database>>,
    pub(super) shared_byte_owners: Vec<Weak<dyn AsRef<[u8]> + Send + Sync>>,
    pub(super) errors: Vec<String>,
    pub(super) dropped: usize,
    #[cfg(any(test, feature = "test-support"))]
    final_glyph_trees: Vec<final_glyphs::FinalGlyphTree>,
    #[cfg(any(test, feature = "test-support"))]
    final_glyph_errors: Vec<final_glyphs::FinalGlyphError>,
    #[cfg(any(test, feature = "test-support"))]
    final_glyph_dropped: usize,
    #[cfg(any(test, feature = "test-support"))]
    final_glyph_paint_calls: u64,
    #[cfg(any(test, feature = "test-support"))]
    final_glyph_record_count: usize,
    #[cfg(any(test, feature = "test-support"))]
    final_glyph_shared_byte_owners: Vec<sources::ByteWeak>,
    #[cfg(any(test, feature = "test-support"))]
    html_font_markups: Vec<serde_json::Value>,
    #[cfg(any(test, feature = "test-support"))]
    html_font_markups_dropped: usize,
    #[cfg(any(test, feature = "test-support"))]
    render_dispatches: Vec<RenderDispatch>,
    #[cfg(any(test, feature = "test-support"))]
    path_custom_hits: u64,
    #[cfg(any(test, feature = "test-support"))]
    path_fallback_hits: u64,
    #[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
    path_paints: Vec<serde_json::Value>,
    #[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
    path_paints_dropped: usize,
    #[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
    crop_stack: Vec<[i64; CROP_RECT_COMPONENTS]>,
    #[cfg(all(any(test, feature = "test-support"), target_os = "macos"))]
    crop_overflow: usize,
}
#[cfg(any(test, feature = "test-support"))]
#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct RenderDispatch {
    text_rasterizer_present: bool,
    object_bounding_box_clip: bool,
}
thread_local! {
    static ROUTE: Cell<Option<SourceRoute>> = const { Cell::new(None) };
    static MODE: Cell<Mode> = const { Cell::new(Mode::Measure) };
    static PASSIVE_AUDIT: Cell<bool> = const { Cell::new(false) };
    static ACTIVE: RefCell<Option<Capture>> = const { RefCell::new(None) };
}
#[path = "svg_rasterize_html_font_audit_scope.rs"]
mod scope;
pub(super) use scope::active;
pub use scope::with_route;
use scope::{actual_audit_json, with_actual_route};
#[path = "svg_rasterize_html_font_audit_selection.rs"]
mod selection;
pub(super) use selection::attempt;
pub(in crate::markdown::svg_rasterize) use selection::record_actual_selected_face;

#[cfg(any(test, feature = "test-support"))]
pub(super) fn begin_final_glyph_paint_call() -> Option<u64> {
    if !PASSIVE_AUDIT.with(Cell::get) {
        return None;
    }
    let mut paint_call = None;
    update(0, |capture| {
        capture.final_glyph_paint_calls = capture.final_glyph_paint_calls.saturating_add(1);
        paint_call = Some(capture.final_glyph_paint_calls);
    });
    paint_call
}

#[cfg(any(test, feature = "test-support"))]
pub(super) fn record_final_glyph_tree(tree: &resvg::usvg::Tree, source_svg: &str, paint_call: u64) {
    if !PASSIVE_AUDIT.with(Cell::get) {
        return;
    }
    final_glyphs::record(tree, source_svg, paint_call);
}

pub(super) fn measure<T>(name: &'static str, operation: impl FnOnce() -> T) -> T {
    if !active() || matches!(MODE.with(Cell::get), Mode::Audit) {
        return operation();
    }
    let started = Instant::now();
    let result = operation();
    stage(name, started.elapsed().as_nanos());
    result
}
fn stage(name: &'static str, elapsed: u128) {
    update(1, |capture| capture.stages.push((name, elapsed)));
}
fn update(cost: usize, operation: impl FnOnce(&mut Capture)) {
    ACTIVE.with(|active| {
        if let Some(capture) = active.borrow_mut().as_mut() {
            let records = capture.stages.len()
                + capture.faces.len()
                + capture.database_owners.len()
                + capture.selected_database_owners.len()
                + capture.shared_byte_owners.len()
                + capture.errors.len();
            if records + cost > MAX_CAPTURED_RECORDS {
                capture.dropped += 1;
            } else {
                operation(capture);
            }
        }
    });
}
fn error(message: &str) {
    update(1, |capture| capture.errors.push(message.into()));
}

#[cfg(test)]
#[path = "svg_rasterize_html_font_lazy_diagnostic_boundary_tests.rs"]
mod boundary_tests;

#[cfg(test)]
fn rasterize_normally(svg: &str) -> Result<crate::markdown::svg_rasterize::RasterizedSvg, String> {
    crate::markdown::svg_rasterize::SvgRasterizeOps::rasterize_html_svg(svg, 1.0)
        .map_err(|error| error.to_string())
}

#[cfg(test)]
fn rasterize_with_audit(svg: &str, observe: impl FnOnce()) -> TestAuditedRasterResult {
    let (audited, audit) =
        crate::markdown::svg_rasterize::SvgRasterizeOps::with_actual_font_source_audit(|| {
            observe();
            crate::markdown::svg_rasterize::SvgRasterizeOps::rasterize_html_svg(svg, 1.0)
                .map_err(|error| error.to_string())
        })
        .map_err(|error| error.to_string())?;
    Ok((audited, audit))
}

#[cfg(test)]
#[path = "svg_rasterize_html_font_lazy_diagnostic_passive_actual_route_tests.rs"]
mod passive_actual_route_tests;
