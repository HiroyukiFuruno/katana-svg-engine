use super::{CachedTypeface, HtmlGlyphRasterizer, SYSTEM_TIMES_FILE};
use resvg::usvg::fontdb::{Database, ID, Source};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Weak},
};

fn times_face(source: Source) -> Result<(Database, ID, u32), String> {
    let mut database = Database::new();
    database.load_font_source(source);
    let (id, index) = database
        .faces()
        .find(|face| face.post_script_name == "Times-Roman")
        .map(|face| (face.id, face.index))
        .ok_or("Times-Roman face missing")?;
    Ok((database, id, index))
}

fn assert_reusable_face(face: &CachedTypeface) -> Result<(), String> {
    if matches!(face, CachedTypeface::ReusableSkia(_)) {
        Ok(())
    } else {
        Err("Times-Roman was not loaded as a reusable native face".into())
    }
}

#[test]
fn immutable_times_ttc_face_reuses_the_native_typeface() -> Result<(), String> {
    let path = PathBuf::from(SYSTEM_TIMES_FILE);
    let (database, id, index) = times_face(Source::File(path.clone()))?;
    assert_eq!(index, 0);
    let rasterizer = HtmlGlyphRasterizer::new(&database);
    let first = rasterizer
        .native_immutable_ttc_face(id, &path, index)
        .ok_or("Times-Roman native face unavailable")?;
    assert_reusable_face(&first)?;
    let first_id = first.as_skia().unique_id();
    let second = rasterizer
        .native_immutable_ttc_face(id, &path, index)
        .ok_or("Times-Roman native face was not reusable")?;
    assert_reusable_face(&second)?;
    assert_eq!(first_id, second.as_skia().unique_id());
    Ok(())
}

#[test]
fn immutable_times_ttc_face_rejects_other_face_indices() -> Result<(), String> {
    let path = PathBuf::from(SYSTEM_TIMES_FILE);
    let (database, id, index) = times_face(Source::File(path.clone()))?;
    let rasterizer = HtmlGlyphRasterizer::new(&database);
    assert!(
        rasterizer
            .native_immutable_ttc_face(id, &path, index + 1)
            .is_none()
    );

    let other_id = database
        .faces()
        .find_map(|face| {
            database
                .face_source(face.id)
                .is_some_and(|(_, face_index)| face.id != id && face_index != 0)
                .then_some(face.id)
        })
        .ok_or("Times.ttc has no other indexed face")?;
    let other_index = database
        .face_source(other_id)
        .ok_or("other Times face source missing")?
        .1;
    assert!(
        rasterizer
            .native_immutable_ttc_face(other_id, &path, other_index)
            .is_none()
    );

    Ok(())
}

#[test]
fn immutable_times_ttc_face_rejects_unregistered_shared_sources() -> Result<(), String> {
    let path = PathBuf::from(SYSTEM_TIMES_FILE);
    let bytes = std::fs::read(&path).map_err(|error| error.to_string())?;
    let (shared_database, shared_id, shared_index) =
        times_face(Source::SharedFile(path.clone(), Arc::new(bytes)))?;
    let shared_rasterizer = HtmlGlyphRasterizer::new(&shared_database);
    assert!(
        shared_rasterizer
            .native_immutable_ttc_face(shared_id, &path, shared_index)
            .is_none()
    );
    Ok(())
}

#[test]
fn native_times_typeface_does_not_retain_mapped_bytes() -> Result<(), String> {
    use crate::markdown::svg_rasterize::text_shaping::{
        harfrust::map_immutable_font_data, stamp_path_uncached,
    };

    let path = Path::new(SYSTEM_TIMES_FILE).to_path_buf();
    let stamp = stamp_path_uncached(&path).map_err(|_| "Times stamp unavailable")?;
    /* WHY: 他の回帰から同じ書体を描画しても、専用マッピングの保持だけを判定する。 */
    let mapping = map_immutable_font_data(&path, stamp.file_length())?;
    let weak = Arc::downgrade(&mapping);
    let (database, id, index) = times_face(Source::File(path.clone()))?;
    let rasterizer = HtmlGlyphRasterizer::new(&database);
    let face = rasterizer
        .registered_file_face(id, &path, index, stamp, &mapping)
        .ok_or("Times-Roman native face unavailable")?;
    assert_reusable_face(&face)?;
    drop(mapping);
    assert!(Weak::upgrade(&weak).is_none());
    assert_reusable_face(&face)?;
    Ok(())
}
