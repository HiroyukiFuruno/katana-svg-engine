use super::{CachedTypeface, HtmlGlyphRasterizer};
use crate::markdown::svg_rasterize::hiragino_pron;
use crate::markdown::svg_rasterize::text_shaping::{immutable_font_mappings, stamp_path_uncached};
use resvg::usvg::fontdb::{ID, Source};
use std::path::Path;

const SYSTEM_FONT_ROOT: &str = "/System/Library/Fonts";
const SYSTEM_TIMES_FILE: &str = "/System/Library/Fonts/Times.ttc";

impl HtmlGlyphRasterizer<'_> {
    pub(super) fn native_immutable_ttc_face(
        &self,
        id: ID,
        path: &Path,
        index: u32,
    ) -> Option<CachedTypeface> {
        let face = self.database.face(id)?;
        if !eligible_collection(path, index, &face.post_script_name) {
            return None;
        }
        let Source::File(source) = &face.source else {
            return None;
        };
        if source != path || face.index != index {
            return None;
        }
        let stamp = stamp_path_uncached(path).ok()?;
        let bytes = immutable_font_mappings::acquire(path, &stamp, stamp.file_length())?;
        if !bytes.as_ref().as_ref().starts_with(b"ttcf") {
            return None;
        }
        /* WHY: 既存の実体照合を通った書体だけを返し、スナップショットの重複保持を避ける。 */
        let native = self.registered_file_face(id, path, index, stamp.clone(), &bytes)?;
        (stamp_path_uncached(path).ok().as_ref() == Some(&stamp)).then_some(native)
    }
}

fn eligible_collection(path: &Path, index: u32, name: &str) -> bool {
    (path == Path::new(SYSTEM_TIMES_FILE) && index == 0 && name == "Times-Roman")
        // 既知の標準書体も実体照合を経て開き、描画時にTTCを複製しない。
        || (index != 0 && hiragino_pron::matches_file(path, name))
        || (path.starts_with(SYSTEM_FONT_ROOT)
            && index != 0
            && name.starts_with(".HiraKakuInterface-"))
}

#[cfg(test)]
#[path = "svg_rasterize_html_glyph_hiragino_pron_tests.rs"]
mod hiragino_tests;

#[cfg(test)]
#[path = "svg_rasterize_html_glyph_immutable_ttc_tests.rs"]
mod tests;
