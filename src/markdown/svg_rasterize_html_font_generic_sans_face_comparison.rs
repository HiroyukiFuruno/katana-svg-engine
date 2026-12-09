use resvg::usvg::fontdb::{Database, FaceInfo, ID, Source};
use std::path::Path;

pub(in crate::markdown::svg_rasterize::font::html) fn assert_same_face(
    left_db: &Database,
    left_id: ID,
    right_db: &Database,
    right_id: ID,
) -> Result<(), String> {
    let left = left_db.face(left_id).ok_or("known face missing")?;
    let right = right_db.face(right_id).ok_or("eager face missing")?;
    assert_same_file_backed_source(left, right)?;
    assert_same_face_bytes(left_db, left_id, right_db, right_id)?;
    assert_same_face_metadata(left, right);
    Ok(())
}

fn assert_same_file_backed_source(left: &FaceInfo, right: &FaceInfo) -> Result<(), String> {
    let left_path = file_backed_path(&left.source).ok_or("known face is not file-backed")?;
    let right_path = file_backed_path(&right.source).ok_or("eager face is not file-backed")?;
    assert_eq!(left_path, right_path);
    Ok(())
}

fn file_backed_path(source: &Source) -> Option<&Path> {
    match source {
        Source::File(path) | Source::SharedFile(path, _) => Some(path),
        Source::Binary(_) => None,
    }
}

pub(in crate::markdown::svg_rasterize::font::html) fn assert_same_face_bytes(
    left: &Database,
    left_id: ID,
    right: &Database,
    right_id: ID,
) -> Result<(), String> {
    let bytes_match = left
        .with_face_data(left_id, |left_bytes, left_index| {
            right.with_face_data(right_id, |right_bytes, right_index| {
                left_index == right_index && left_bytes == right_bytes
            })
        })
        .flatten()
        .ok_or("real face bytes are unavailable")?;
    if !bytes_match {
        return Err("real face bytes or source indices differ".into());
    }
    Ok(())
}

fn assert_same_face_metadata(left: &FaceInfo, right: &FaceInfo) {
    assert_eq!(
        (
            left.index,
            &left.families,
            &left.post_script_name,
            left.weight,
            left.style,
            left.stretch,
            left.monospaced
        ),
        (
            right.index,
            &right.families,
            &right.post_script_name,
            right.weight,
            right.style,
            right.stretch,
            right.monospaced
        )
    );
}

pub(in crate::markdown::svg_rasterize::font::html) fn metrics(
    database: &Database,
    id: ID,
) -> Result<(u16, i16, i16, i16), String> {
    database
        .with_face_data(id, |data, index| {
            let face = rustybuzz::ttf_parser::Face::parse(data, index).ok()?;
            Some((
                face.units_per_em(),
                face.ascender(),
                face.descender(),
                face.line_gap(),
            ))
        })
        .flatten()
        .ok_or_else(|| "real face metrics missing".to_string())
}
