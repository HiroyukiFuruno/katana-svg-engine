use super::{CachedTypeface, HtmlGlyphRasterizer, eligible_collection};
use crate::markdown::svg_rasterize::font::html_rasterizer_options;
use crate::markdown::svg_rasterize::hiragino_pron::{BOLD, PRON_PATHS, REGULAR};
use crate::markdown::svg_rasterize::physical_font_face::repack_face;
use crate::markdown::svg_rasterize::text_shaping::{immutable_font_mappings, stamp_path_uncached};
use crate::markdown::svg_rasterize::{HtmlFontStyle, SvgRasterizeOps};
use resvg::usvg::fontdb::{Database, Source};
use skia_safe::{Data, Font, FontMgr, Typeface};
use std::path::Path;
use std::sync::Arc;

const SAMPLE: &str = "追加実行入力状態あア AV";

fn compare_glyphs(native: &Typeface, bytes: &[u8], index: u32) -> Result<(), String> {
    let repacked = Data::new_with_owner(repack_face(bytes, index)?);
    let reference = FontMgr::default()
        .new_from_data(repacked, Some(0))
        .ok_or("repacked reference missing")?;
    assert_eq!(reference.count_glyphs(), native.count_glyphs());
    assert_eq!(reference.units_per_em(), native.units_per_em());
    let before = Font::from_typeface(reference, 16.0);
    let after = Font::from_typeface(native.clone(), 16.0);
    let ids = before.str_to_glyphs_vec(SAMPLE);
    assert!(!ids.contains(&0));
    assert_eq!(ids, after.str_to_glyphs_vec(SAMPLE));
    for id in ids {
        assert!(before.get_path(id) == after.get_path(id));
    }
    Ok(())
}

#[test]
fn cjk_text_uses_verified_native_faces_with_unchanged_glyphs() -> Result<(), String> {
    for (name, file) in [REGULAR, BOLD].into_iter().zip(PRON_PATHS) {
        let path = Path::new(file);
        let mut database = Database::new();
        database.load_font_source(Source::File(path.to_owned()));
        let face = database
            .faces()
            .find(|face| face.post_script_name == name)
            .ok_or("missing installed Hiragino ProN face")?;
        assert_ne!(face.index, 0);
        let rasterizer = HtmlGlyphRasterizer::new(&database);
        let native = rasterizer
            .native_immutable_ttc_face(face.id, path, face.index)
            .ok_or("ProN face not admitted")?;
        assert!(matches!(native, CachedTypeface::ReusableSkia(_)));
        let loaded = rasterizer
            .load_file_typeface(face.id, path, face.index)?
            .ok_or("glyph path returned no face")?;
        assert_eq!(native.as_skia().unique_id(), loaded.as_skia().unique_id());
        database
            .with_face_data(face.id, |bytes, index| {
                compare_glyphs(native.as_skia(), bytes, index)
            })
            .ok_or("unavailable TTC bytes")??;
        assert!(
            rasterizer
                .native_immutable_ttc_face(face.id, path, face.index + 1)
                .is_none()
        );
    }
    Ok(())
}

#[test]
fn pron_rejects_other_paths_weights_and_primary_faces() -> Result<(), String> {
    let folder = tempfile::tempdir().map_err(|error| error.to_string())?;
    for (name, file) in [REGULAR, BOLD].into_iter().zip(PRON_PATHS) {
        let path = Path::new(file);
        let alias = folder.path().join(name);
        std::os::unix::fs::symlink(path, &alias).map_err(|error| error.to_string())?;
        let other = if name == REGULAR { BOLD } else { REGULAR };
        assert!(!eligible_collection(&alias, 2, name));
        assert!(!eligible_collection(path, 0, name));
        assert!(!eligible_collection(path, 2, other));
        assert!(!eligible_collection(path, 2, "HiraKakuPro-W3"));
    }
    Ok(())
}

#[test]
fn system_ui_paint_and_shared_producer_reuse_the_same_japanese_face() -> Result<(), String> {
    SvgRasterizeOps::with_html_font_face_cache_scope(|| {
        for (weight, expected) in [(400, REGULAR), (700, BOLD)] {
            let style = HtmlFontStyle {
                family: "system-ui, sans-serif",
                size: 16.0,
                weight,
                italic: false,
                language: Some("ja"),
            };
            let runs = SvgRasterizeOps::html_text_paint_runs("日本語ABC", style)
                .ok_or("missing Japanese run")?;
            let run = runs.first().ok_or("empty run")?;
            assert_eq!(run.text, "日本語");
            let family = &run.family;
            let markup = format!("<text font-family=\"&quot;{family}&quot;\">日本語</text>");
            let options = html_rasterizer_options(&markup);
            let db = &options.fontdb;
            let face = db
                .faces()
                .find(|f| f.families.iter().any(|(name, _)| name == family))
                .ok_or("missing paint face")?;
            assert_eq!(face.post_script_name, expected);
            let rasterizer = HtmlGlyphRasterizer::new(db);
            let (path, index) = rasterizer.face_file(face.id)?.ok_or("missing file")?;
            let painted = rasterizer.ensure_face(face.id)?.ok_or("no paint face")?;
            assert!(matches!(painted.typeface, CachedTypeface::ReusableSkia(_)));
            let stamp = stamp_path_uncached(&path).map_err(|_| "no file stamp")?;
            let bytes = immutable_font_mappings::acquire(&path, &stamp, stamp.file_length())
                .ok_or("no immutable mapping")?;
            let mut shared = Database::new();
            shared.load_font_source(Source::SharedFile(path.clone(), bytes.clone()));
            let id = shared
                .faces()
                .find(|f| f.post_script_name == expected && f.index == index)
                .ok_or("missing shared face")?
                .id;
            let shared_rasterizer = HtmlGlyphRasterizer::new(&shared);
            let (_, reused) = shared_rasterizer
                .registered_immutable_mapping(id, &path, index)
                .ok_or("mapping not retained")?;
            assert!(Arc::ptr_eq(&bytes, &reused));
            let from_shared = shared_rasterizer.ensure_face(id)?.ok_or("no shared face")?;
            let native = from_shared.typeface.as_skia();
            assert_eq!(native.unique_id(), painted.typeface.as_skia().unique_id());
            compare_glyphs(native, bytes.as_ref().as_ref(), index)?;
        }
        Ok(())
    })
}
