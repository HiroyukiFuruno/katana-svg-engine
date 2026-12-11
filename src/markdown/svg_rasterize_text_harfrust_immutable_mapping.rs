use super::super::super::font::{FontSourceGeneration, font_source_generation_uncached};
use super::super::super::immutable_font_mappings::acquire_verified;
#[cfg(test)]
use super::super::super::immutable_font_mappings::eligible_mount;
#[cfg(test)]
use super::super::super::immutable_font_mappings::filesystem_error_to_string;
pub(in crate::markdown::svg_rasterize) use super::super::super::immutable_font_mappings::{
    MappedFontBytes, eligible_path, map_immutable_font_data,
};
use super::entry::{CacheKey, FontHandle};
use harfrust::font::Font;
use resvg::usvg::fontdb::{Database, ID, Source};
use std::path::Path;

pub(super) fn try_load(
    database: &Database,
    face_id: ID,
    path: &Path,
    face_index: u32,
    key: CacheKey,
    generation: FontSourceGeneration,
    length: u64,
) -> Result<Option<FontHandle>, String> {
    if !eligible_source(database, face_id, path, face_index, length)? {
        return Ok(None);
    }
    map_checked_font(database, face_id, path, face_index, key, generation, length).map(Some)
}

pub(super) fn map_checked_font(
    database: &Database,
    face_id: ID,
    path: &Path,
    face_index: u32,
    key: CacheKey,
    generation: FontSourceGeneration,
    length: u64,
) -> Result<FontHandle, String> {
    super::admit_source_budget(length as usize);
    let stamp = generation
        .file_stamp()
        .ok_or("immutable font generation changed")?;
    let bytes = acquire_verified(path, stamp, length)?;
    let font = Font::new(bytes, face_index).ok_or("immutable font mapping invalid")?;
    if font_source_generation_uncached(database, face_id) != generation {
        return Err("immutable font generation changed".to_owned());
    }
    Ok(mapped_handle(font, key, length))
}

fn mapped_handle(font: Font, key: CacheKey, length: u64) -> FontHandle {
    FontHandle {
        font,
        key: Some(key),
        poisoned: None,
        retained_source_bytes: length as usize,
    }
}

pub(in crate::markdown::svg_rasterize) fn eligible_source(
    database: &Database,
    face_id: ID,
    path: &Path,
    face_index: u32,
    length: u64,
) -> Result<bool, String> {
    let Some((Source::File(source), source_index)) = database.face_source(face_id) else {
        return Ok(false);
    };
    if source != path || source_index != face_index {
        return Ok(false);
    }
    eligible_path(path, length)
}

#[cfg(test)]
#[path = "svg_rasterize_text_harfrust_immutable_mapping_boundary_tests.rs"]
mod boundary_tests;

#[cfg(test)]
#[path = "svg_rasterize_text_harfrust_immutable_mapping_tests.rs"]
mod tests;
