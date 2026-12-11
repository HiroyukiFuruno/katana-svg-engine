use super::super::text_shaping::harfrust::{
    MappedFontBytes, eligible_immutable_system_path, map_immutable_font_data,
};
use super::super::text_shaping::{FileStamp, immutable_font_mappings, stamp_path_uncached};
use super::types::{CachedTypeface, FaceMetadata};
use super::{CachedFace, HtmlGlyphRasterizer};
use katana_render_support::resource_bytes::{FontSnapshot, ResourceBytes};
use resvg::usvg;
#[cfg(test)]
use skia_safe::Data;

use std::{path::Path, sync::Arc};

struct FontBytes(Arc<FontSnapshot>);

#[cfg(test)]
mod tests {
    use super::*;
    use resvg::usvg::fontdb::{Database, Source};

    #[test]
    fn glyphs_reuse_only_the_registered_immutable_mapping() -> Result<(), Box<dyn std::error::Error>>
    {
        let path = Path::new("/System/Library/Fonts/ヒラギノ明朝 ProN.ttc").canonicalize()?;
        let stamp = stamp_path_uncached(&path).map_err(|_| "system font stamp unavailable")?;
        let length = stamp.file_length();
        let from_selection = immutable_font_mappings::acquire(&path, &stamp, length)
            .ok_or("selected system font mapping unavailable")?;
        let other_mapping = map_immutable_font_data(&path, length)?;
        let mut database = Database::new();
        let ids =
            database.load_font_source(Source::SharedFile(path.clone(), from_selection.clone()));
        let registered = *ids.first().ok_or("selected font face unavailable")?;
        let index = database
            .face(registered)
            .ok_or("selected font face missing")?
            .index;
        let ids = database.load_font_source(Source::SharedFile(path.clone(), other_mapping));
        let unregistered = *ids.first().ok_or("independent font face unavailable")?;

        let rasterizer = HtmlGlyphRasterizer::new(&database);
        let (_, reused) = rasterizer
            .registered_immutable_mapping(registered, &path, index)
            .ok_or("glyphs did not reuse selected font mapping")?;
        assert!(Arc::ptr_eq(&reused, &from_selection));
        assert!(
            rasterizer
                .registered_immutable_mapping(unregistered, &path, index)
                .is_none()
        );
        let first = rasterizer
            .ensure_face(registered)?
            .ok_or("native face missing")?;
        let second = HtmlGlyphRasterizer::new(&database)
            .ensure_face(registered)?
            .ok_or("cached native face missing")?;
        assert_eq!(
            first.typeface.as_skia().unique_id(),
            second.typeface.as_skia().unique_id()
        );
        let mapping = Arc::downgrade(&reused);
        drop((first, second));
        drop(rasterizer);
        drop(reused);
        drop(from_selection);
        drop(database);
        assert!(mapping.upgrade().is_none());
        Ok(())
    }
}

impl AsRef<[u8]> for FontBytes {
    fn as_ref(&self) -> &[u8] {
        self.0.as_ref().as_ref()
    }
}

#[path = "svg_rasterize_html_glyph_face_metadata.rs"]
mod metadata;
#[path = "svg_rasterize_html_glyph_physical_cache.rs"]
pub(super) mod physical_cache;
#[path = "svg_rasterize_html_glyph_system_variable.rs"]
mod system_variable;
use metadata::parsed_face_metadata;

impl HtmlGlyphRasterizer<'_> {
    pub(super) fn ensure_face(&self, id: usvg::fontdb::ID) -> Result<Option<CachedFace>, String> {
        if let Some(face) = self.faces.borrow().get(&id) {
            return Ok(face.clone());
        }
        let Some((path, index)) = self.face_file(id)? else {
            self.faces.borrow_mut().insert(id, None);
            return Ok(None);
        };
        let metadata = self.face_metadata(id)?;
        if metadata.unsupported {
            self.faces.borrow_mut().insert(id, None);
            return Ok(None);
        }
        let Some(typeface) = self.load_file_typeface(id, &path, index)? else {
            self.faces.borrow_mut().insert(id, None);
            return Ok(None);
        };
        let face = CachedFace {
            typeface,
            upem: metadata.upem,
            ascent: metadata.ascent,
            descent: metadata.descent,
            x_height: metadata.x_height,
        };
        self.faces.borrow_mut().insert(id, Some(face.clone()));
        Ok(Some(face))
    }

    pub(super) fn load_file_typeface(
        &self,
        id: usvg::fontdb::ID,
        path: &Path,
        index: u32,
    ) -> Result<Option<CachedTypeface>, String> {
        let registered = self.registered_immutable_mapping(id, path, index);
        if let Some(typeface) = self.system_variable_face(id, path, index, registered.as_ref()) {
            return Ok(Some(typeface));
        }
        if let Some((stamp, bytes)) = &registered
            && let Some(typeface) = self.registered_file_face(id, path, index, stamp.clone(), bytes)
        {
            return Ok(Some(typeface));
        }
        let snapshot = self.face_snapshot(id, path, registered.is_some())?;
        self.cached_file_face(id, path, index, snapshot)
    }

    fn registered_immutable_mapping(
        &self,
        id: usvg::fontdb::ID,
        path: &Path,
        index: u32,
    ) -> Option<(FileStamp, MappedFontBytes)> {
        let (usvg::fontdb::Source::SharedFile(registered, bytes), face_index) =
            self.database.face_source(id)?
        else {
            return None;
        };
        if registered != path || face_index != index {
            return None;
        }
        let stamp = stamp_path_uncached(path).ok()?;
        /* WHY: 選択時に検証した読み取り専用mappingを使い、TTC全体の再読み込みを避ける。 */
        immutable_font_mappings::contains(path, &stamp, &bytes).then_some((stamp, bytes))
    }

    #[cfg(test)]
    pub(super) fn create_backend_face(
        &self,
        data: &Data,
        index: u32,
    ) -> Result<Option<CachedTypeface>, String> {
        use sha2::{Digest, Sha256};
        let digest = Sha256::digest(data.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        self.cached_backend_face(digest, index, || (data.clone(), None))
            .map(|face| face.map(CachedTypeface::Skia))
    }

    pub(super) fn face_file(
        &self,
        id: usvg::fontdb::ID,
    ) -> Result<Option<(std::path::PathBuf, u32)>, String> {
        let Some((source, index)) = self.database.face_source(id) else {
            return Err(format!("SVG font face {id:?} is unavailable"));
        };
        match source {
            usvg::fontdb::Source::File(path) | usvg::fontdb::Source::SharedFile(path, _) => {
                Ok(Some((path, index)))
            }
            usvg::fontdb::Source::Binary(_) => Ok(None),
        }
    }

    pub(super) fn face_metadata(&self, id: usvg::fontdb::ID) -> Result<FaceMetadata, String> {
        self.face_metadata_at(id, None)
    }

    pub(super) fn face_metadata_at(
        &self,
        id: usvg::fontdb::ID,
        variations: Option<&[usvg::FontVariation]>,
    ) -> Result<FaceMetadata, String> {
        self.database
            .with_face_data(id, |bytes, index| {
                parsed_face_metadata(bytes, index, variations)
            })
            .flatten()
            .ok_or_else(|| format!("SVG font face {id:?} cannot be parsed"))
    }

    #[cfg(test)]
    pub(super) fn map_face_data(&self, id: usvg::fontdb::ID, path: &Path) -> Result<Data, String> {
        Ok(Data::new_with_owner(FontBytes(
            self.face_snapshot(id, path, false)?,
        )))
    }

    fn face_snapshot(
        &self,
        id: usvg::fontdb::ID,
        path: &Path,
        registered_immutable: bool,
    ) -> Result<Arc<FontSnapshot>, String> {
        let snapshot = ResourceBytes::font_snapshot(path, |length| {
            eligible_immutable_system_path(path, length)
                .ok()
                .filter(|eligible| *eligible)?;
            map_immutable_font_data(path, length).ok()
        })
        .map_err(|_| format!("SVG font file {} cannot be mapped", path.display()))?;
        /* WHY: 読み取り専用のシステムスナップショットでは同じパスの内容が変わらない。 */
        if snapshot.is_immutable_mapping()
            && (registered_immutable
                || matches!(
                    self.database.face_source(id),
                    Some((usvg::fontdb::Source::File(registered), _)) if registered == path
                ))
        {
            return Ok(snapshot);
        }
        self.verify_face_snapshot(id, path, snapshot)
    }

    fn verify_face_snapshot(
        &self,
        id: usvg::fontdb::ID,
        path: &Path,
        snapshot: Arc<FontSnapshot>,
    ) -> Result<Arc<FontSnapshot>, String> {
        let Some(same_bytes) = self
            .database
            .with_face_data(id, |bytes, _| bytes == snapshot.as_ref().as_ref())
        else {
            return Err(format!("SVG font face {id:?} data is unavailable"));
        };
        if !same_bytes {
            return Err(format!(
                "SVG font file {} differs from parsed face",
                path.display()
            ));
        }
        Ok(snapshot)
    }
}
