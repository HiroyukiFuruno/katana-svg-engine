use super::HtmlGlyphRasterizer;
use crate::markdown::svg_rasterize::text_shaping::harfrust::{
    eligible_immutable_system_path, map_immutable_font_data,
};
use katana_render_support::resource_bytes::{FontSnapshot, ResourceBytes};
use resvg::usvg;
use std::{path::Path, sync::Arc};

impl HtmlGlyphRasterizer<'_> {
    pub(super) fn face_snapshot(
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
