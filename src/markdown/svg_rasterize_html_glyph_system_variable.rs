use super::physical_cache::native_ttc::{
    SYSTEM_VARIABLE_FILE, SYSTEM_VARIABLE_NAME, system_variable_typeface,
};
use super::{CachedTypeface, HtmlGlyphRasterizer};
use crate::markdown::svg_rasterize::text_shaping::{
    FileStamp, harfrust::MappedFontBytes, immutable_font_mappings, stamp_path_uncached,
};
use moka::sync::Cache;
use resvg::usvg::fontdb::{ID, Source};
use skia_safe::Typeface;
use std::{path::Path, sync::OnceLock};

const SYSTEM_VARIABLE_CACHE_LIMIT: u64 = 2;
type SystemVariableCache = Cache<FileStamp, Option<Typeface>>;
static SYSTEM_VARIABLE_FACES: OnceLock<SystemVariableCache> = OnceLock::new();

impl HtmlGlyphRasterizer<'_> {
    pub(super) fn system_variable_face(
        &self,
        id: ID,
        path: &Path,
        index: u32,
        registered: Option<&(FileStamp, MappedFontBytes)>,
    ) -> Option<CachedTypeface> {
        if index != 0 || path != Path::new(SYSTEM_VARIABLE_FILE) {
            return None;
        }
        let stamp = match registered {
            Some((stamp, _)) => stamp.clone(),
            None => {
                let (Source::File(file), source_index) = self.database.face_source(id)? else {
                    return None;
                };
                if file != path || source_index != index {
                    return None;
                }
                stamp_path_uncached(path).ok()?
            }
        };
        let face = self.database.face(id)?;
        if face.post_script_name != SYSTEM_VARIABLE_NAME {
            return None;
        }
        let native = SYSTEM_VARIABLE_FACES
            .get_or_init(|| Cache::new(SYSTEM_VARIABLE_CACHE_LIMIT))
            .get_with(stamp.clone(), || {
                let bytes = match registered {
                    Some((_, bytes)) => bytes.clone(),
                    None => immutable_font_mappings::acquire(path, &stamp, stamp.file_length())?,
                };
                system_variable_typeface(path, &face.post_script_name, bytes.as_ref().as_ref())
            })?;
        /* WHY: 共有キャッシュはCoreText由来の書体だけを保持し、セッションのmappingを保持しない。 */
        (stamp_path_uncached(path).ok().as_ref() == Some(&stamp))
            .then_some(CachedTypeface::NativeSingleFaceVariable(native))
    }
}
