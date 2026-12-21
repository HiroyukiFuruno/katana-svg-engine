use super::super::super::super::{
    GeneratedClipProvenance, GeneratedHtmlTextProvenance, RasterizedSvg, SvgRasterizeError,
    SvgRasterizeOps,
};
use super::super::discovery::KnownCacheValue;
use super::super::{discovery_cache, lazy_diagnostic, raster_observer};
use super::{
    HtmlFontRequest, KnownOptions, ParsedHtmlDocument, install, parse_document, prepared_ascii,
    text_shaping,
};
use resvg::usvg;
use std::sync::{Arc, atomic::AtomicBool};

pub(in crate::markdown::svg_rasterize) fn rasterize(
    svg: &str,
    scale: f32,
    provenance: &GeneratedClipProvenance,
    html_text: &GeneratedHtmlTextProvenance,
) -> Result<RasterizedSvg, SvgRasterizeError> {
    let paint_call = lazy_diagnostic::begin_final_glyph_paint_call();
    let compatible = SvgRasterizeOps::preprocess_for_rasterizer(svg);
    let (tree, document) =
        lazy_diagnostic::measure("lazy_parse_inclusive", || parse_document(&compatible, svg))
            .map_err(|error| SvgRasterizeError::ParseFailed(error.to_string()))?;
    let rendered = lazy_diagnostic::measure("render_tree", || {
        SvgRasterizeOps::render_html_tree_with_text_provenance(
            &tree,
            scale,
            &compatible,
            provenance,
            html_text,
            &document,
        )
    });
    if rendered.is_ok()
        && let Some(paint_call) = paint_call
    {
        lazy_diagnostic::record_final_glyph_tree(&tree, svg, paint_call);
    }
    rendered
}

pub(in crate::markdown::svg_rasterize) fn prepare(
    document: &ParsedHtmlDocument<'_>,
    markup: &str,
) -> Option<KnownOptions> {
    let request = HtmlFontRequest::from_markup(markup);
    let text = prepared_ascii(document)?;
    let value = lazy_diagnostic::measure("file_fixture_database_build", || {
        lazy_diagnostic::file_fixture_database(&request)
    });
    prepare_file_options(value, text)
}

pub(super) fn prepare_file_options(
    value: Option<KnownCacheValue>,
    text: String,
) -> Option<KnownOptions> {
    let value = discovery_cache::observe_known_font(value)?;
    let proof = value.proof;
    let (database, proof) = lazy_diagnostic::select_database(&value.database, proof)?;
    Some(finish_options(database, proof, text))
}

fn finish_options(
    database: Arc<usvg::fontdb::Database>,
    proof: Arc<super::super::proof::CreationProof>,
    text: String,
) -> KnownOptions {
    let mut options = super::super::super::rasterizer_options_with_font_db(database);
    text_shaping::install_html_font_resolver(&mut options);
    let valid = Arc::new(AtomicBool::new(true));
    let selected = Arc::new(AtomicBool::new(false));
    install(
        &mut options,
        proof,
        text,
        Arc::clone(&valid),
        Arc::clone(&selected),
    );
    capture_selected(&mut options);
    raster_observer::prepare_ready();
    (options, valid, selected, None)
}

fn capture_selected(options: &mut usvg::Options<'static>) {
    if !lazy_diagnostic::active() {
        return;
    }
    let selector = std::mem::replace(
        &mut options.font_resolver.select_font,
        usvg::FontResolver::default_font_selector(),
    );
    options.font_resolver.select_font = Box::new(move |font, database| {
        let actual = selector(font, database);
        lazy_diagnostic::record_selected_face(database, actual);
        actual
    });
}
