use super::{FONT, TestResult, font_fixture_tests::fixture_database, usvg};
use crate::svg_engine::usvg::flatten::DatabaseExt as FlattenDatabaseExt;
use crate::svg_engine::usvg::layout::DatabaseExt as LayoutDatabaseExt;
use rstest::rstest;
use std::sync::Arc;

const SVG_FONT: &[u8] = include_bytes!(
    "../tests/svg-engine-fixtures/upstream/resvg/tests/fonts/TwitterColorEmoji.subset.ttf"
);
const SHARED_SVG_FONT: &[u8] = include_bytes!(
    "../tests/svg-engine-fixtures/upstream/resvg/tests/fonts/NotoColorEmojiCOLR.subset.ttf"
);
const CBDT_FONT: &[u8] = include_bytes!(
    "../tests/svg-engine-fixtures/upstream/resvg/tests/fonts/NotoColorEmojiCBDT.subset.ttf"
);
const SBIX_FONT: &[u8] =
    include_bytes!("../tests/svg-engine-fixtures/upstream/resvg/tests/fonts/CFF-and-SBIX.otf");
const SBIX_TEXT_SOURCE: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="48" height="48"><text id="sbix" x="4" y="36" font-size="32">A</text></svg>"#;
const COLR_FONT: &[u8] =
    include_bytes!("../tests/svg-engine-fixtures/colr-public-fonts/colr_1.ttf");
const COLR_GLYPH: u32 = 9;

#[derive(Clone, Copy)]
enum Backend {
    Outline,
    Raster,
    Svg,
    Colr,
}

#[derive(Clone, Copy)]
enum TestGlyph {
    Character(char),
    Id(u32),
}

#[rstest]
#[case(FONT, false)]
#[case(SVG_FONT, true)]
#[case(COLR_FONT, true)]
#[case(CBDT_FONT, true)]
#[case(SBIX_FONT, true)]
fn glyph_capabilities_keep_supported_embedded_formats(
    #[case] bytes: &[u8],
    #[case] expected: bool,
) -> TestResult<()> {
    let (database, id) = fixture_database(bytes)?;
    let capabilities = database
        .glyph_capabilities(id)
        .ok_or("fixture font capabilities unavailable")?;
    assert_eq!(capabilities.has_embedded_glyphs, expected);
    Ok(())
}

fn fixture_glyph(bytes: &[u8], glyph: TestGlyph) -> TestResult<usvg::GlyphId> {
    let id = match glyph {
        TestGlyph::Id(id) => id,
        TestGlyph::Character(character) => {
            let font = rustybuzz::ttf_parser::Face::parse(bytes, 0)
                .map_err(|error| format!("fixture font parsing failed: {error:?}"))?;
            u32::from(
                font.glyph_index(character)
                    .ok_or("fixture glyph missing")?
                    .0,
            )
        }
    };
    Ok(usvg::GlyphId(id))
}

fn backend_has_glyph(
    database: &usvg::fontdb::Database,
    face: usvg::fontdb::ID,
    glyph: usvg::GlyphId,
    backend: Backend,
) -> bool {
    match backend {
        Backend::Outline => FlattenDatabaseExt::outline(database, face, glyph, &[]).is_some(),
        Backend::Raster => FlattenDatabaseExt::raster(database, face, glyph).is_some(),
        Backend::Svg => FlattenDatabaseExt::svg(database, face, glyph).is_some(),
        Backend::Colr => FlattenDatabaseExt::colr(database, face, glyph, &[]).is_some(),
    }
}

fn bitmap_options(bytes: &[u8]) -> TestResult<usvg::Options<'static>> {
    let (fontdb, face_id) = fixture_database(bytes)?;
    let family = fontdb
        .face(face_id)
        .and_then(|face| face.families.first())
        .ok_or("bitmap font family missing")?
        .0
        .clone();
    Ok(usvg::Options {
        fontdb,
        font_family: family,
        ..usvg::Options::default()
    })
}

#[path = "svg_engine_text_bitmap_mask_tests.rs"]
mod bitmap_mask_tests;

fn render_clip_fixture(tree: &usvg::Tree) -> TestResult<tiny_skia::Pixmap> {
    let size = tree.size().to_int_size();
    let mut pixmap = tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("pixmap missing")?;
    crate::svg_engine::resvg::render(tree, tiny_skia::Transform::identity(), &mut pixmap.as_mut());
    Ok(pixmap)
}

#[path = "svg_engine_text_bitmap_clip_tests.rs"]
mod bitmap_clip_tests;
#[path = "svg_engine_text_embedded_glyph_tests.rs"]
mod embedded_glyph_tests;
#[path = "svg_engine_text_flatten_malformed_tests.rs"]
mod malformed_tests;

#[rstest]
#[case::outline(FONT, TestGlyph::Character('A'), Backend::Outline)]
#[case::svg(SVG_FONT, TestGlyph::Character('😀'), Backend::Svg)]
#[case::cbdt(CBDT_FONT, TestGlyph::Character('😀'), Backend::Raster)]
#[case::sbix(SBIX_FONT, TestGlyph::Character('A'), Backend::Raster)]
#[case::colr(COLR_FONT, TestGlyph::Id(COLR_GLYPH), Backend::Colr)]
fn removed_face_is_rejected_by_font_and_flatten_backends(
    #[case] bytes: &[u8],
    #[case] test_glyph: TestGlyph,
    #[case] backend: Backend,
) -> TestResult<()> {
    let (mut database, face) = fixture_database(bytes)?;
    let glyph = fixture_glyph(bytes, test_glyph)?;
    assert!(LayoutDatabaseExt::load_font(database.as_ref(), face, &[]).is_some());
    assert!(backend_has_glyph(&database, face, glyph, backend));
    Arc::get_mut(&mut database)
        .ok_or("font database unexpectedly shared")?
        .remove_face(face);
    assert!(LayoutDatabaseExt::load_font(database.as_ref(), face, &[]).is_none());
    for backend in [
        Backend::Outline,
        Backend::Raster,
        Backend::Svg,
        Backend::Colr,
    ] {
        assert!(!backend_has_glyph(&database, face, glyph, backend));
    }
    Ok(())
}
