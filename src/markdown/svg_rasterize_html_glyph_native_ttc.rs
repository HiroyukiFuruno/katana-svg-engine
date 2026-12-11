use crate::markdown::svg_rasterize::coretext_descriptor::{descriptor_name, descriptor_path};
use objc2_core_foundation::{CFArray, CFRetained, CFURL};
use objc2_core_text::{
    CTFont, CTFontDescriptor, CTFontManagerCreateFontDescriptorsFromURL, CTFontSymbolicTraits,
    CTFontUIFontType,
};
use rustybuzz::ttf_parser::{self, Face, Tag};
use skia_safe::Typeface;
use std::path::Path;

const TYPEFACE_SIZE: f64 = 16.0;
const NAME_TAG: [u8; 4] = *b"name";
pub(in crate::markdown::svg_rasterize::html_glyph) const SYSTEM_VARIABLE_FILE: &str =
    "/System/Library/Fonts/SFNS.ttf";
pub(in crate::markdown::svg_rasterize::html_glyph) const SYSTEM_VARIABLE_NAME: &str =
    ".SFNS-Regular";

pub(in crate::markdown::svg_rasterize::html_glyph) fn typeface(
    path: &Path,
    index: u32,
    name: &str,
    bytes: &[u8],
) -> Option<Typeface> {
    if index == 0 || !name.starts_with(".HiraKakuInterface-") {
        return None;
    }
    selected_typeface(path, index, name, bytes)
}

pub(in crate::markdown::svg_rasterize::html_glyph) fn selected_typeface(
    path: &Path,
    index: u32,
    name: &str,
    bytes: &[u8],
) -> Option<Typeface> {
    reuse_selected_typeface(path, index, name, bytes, None)
}

pub(in crate::markdown::svg_rasterize::html_glyph) fn reuse_selected_typeface(
    path: &Path,
    index: u32,
    name: &str,
    bytes: &[u8],
    selected: Option<&CTFont>,
) -> Option<Typeface> {
    let face = Face::parse(bytes, index).ok()?;
    if face.raw_face().table(Tag::from_bytes(b"fvar")).is_some() {
        return None;
    }
    let name_table = face.raw_face().table(Tag::from_bytes(&NAME_TAG))?;
    if !unique_name_table(bytes, index, name_table)? {
        return None;
    }
    /* WHY: 選択段階で得た静的書体を、再度URLで開く場合と同じ実体検査で再利用する。 */
    if let Some(selected) = selected
        && is_untransformed_static_font(selected, &face)
        && let Some(typeface) = verified_skia_typeface(selected, path, name, name_table, &face)
    {
        return Some(typeface);
    }
    let font = font_from_url(path, name)?;
    verified_skia_typeface(&font, path, name, name_table, &face)
}

fn is_untransformed_static_font(font: &CTFont, face: &Face<'_>) -> bool {
    /* SAFETY: CoreTextが返した有効な参照の変換と公開style属性を確認する。 */
    let (m, traits) = unsafe { (font.matrix(), font.symbolic_traits()) };
    [m.a, m.b, m.c, m.d, m.tx, m.ty] == [1.0, 0.0, 0.0, 1.0, 0.0, 0.0]
        && !traits.contains(CTFontSymbolicTraits::VerticalTrait)
        && traits.contains(CTFontSymbolicTraits::ItalicTrait) == face.is_italic()
        && traits.contains(CTFontSymbolicTraits::BoldTrait) == face.is_bold()
}

pub(in crate::markdown::svg_rasterize::html_glyph) fn system_variable_typeface(
    path: &Path,
    name: &str,
    bytes: &[u8],
) -> Option<Typeface> {
    if path != Path::new(SYSTEM_VARIABLE_FILE)
        || name != SYSTEM_VARIABLE_NAME
        || bytes.starts_with(b"ttcf")
    {
        return None;
    }
    let face = Face::parse(bytes, 0).ok()?;
    face.raw_face().table(Tag::from_bytes(b"fvar"))?;
    let name_table = face.raw_face().table(Tag::from_bytes(&NAME_TAG))?;
    /* WHY: URLから開き直さず、システムUIの既存の物理書体を使う。 */
    let font =
        unsafe { CTFont::new_ui_font_for_language(CTFontUIFontType::System, TYPEFACE_SIZE, None) }?;
    let typeface = verified_skia_typeface(&font, path, name, name_table, &face)?;
    (!typeface.variation_design_position()?.is_empty()).then_some(typeface)
}

fn verified_skia_typeface(
    font: &CTFont,
    path: &Path,
    name: &str,
    name_table: &[u8],
    face: &Face<'_>,
) -> Option<Typeface> {
    if !matches_physical_font(font, path, name)? {
        return None;
    }
    /* SAFETY: CoreTextが返した有効な参照を渡し、Skiaが保持する。 */
    let typeface = unsafe { Typeface::from_ct_font(std::ptr::from_ref(font).cast()) }?;
    let actual = typeface.copy_table_data(u32::from_be_bytes(NAME_TAG))?;
    (actual.as_bytes() == name_table
        && typeface.count_glyphs() == usize::from(face.number_of_glyphs())
        && typeface.units_per_em() == Some(i32::from(face.units_per_em())))
    .then_some(typeface)
}

fn unique_name_table(bytes: &[u8], index: u32, name: &[u8]) -> Option<bool> {
    let count = if bytes.starts_with(b"ttcf") {
        ttf_parser::fonts_in_collection(bytes)?
    } else {
        1
    };
    for other in (0..count).filter(|&other| other != index) {
        let face = Face::parse(bytes, other).ok()?;
        if face.raw_face().table(Tag::from_bytes(&NAME_TAG))? == name {
            return Some(false);
        }
    }
    Some(true)
}

fn font_from_url(path: &Path, postscript_name: &str) -> Option<CFRetained<CTFont>> {
    let url = CFURL::from_file_path(path)?;
    /* SAFETY: 有効なファイルURLに対し、公開APIはCTFontDescriptorのみの配列を返す。 */
    let descriptors: CFRetained<CFArray<CTFontDescriptor>> =
        unsafe { CFRetained::cast_unchecked(CTFontManagerCreateFontDescriptorsFromURL(&url)?) };
    let matching = (0..descriptors.len())
        .filter_map(|index| descriptors.get(index))
        .filter(|item| descriptor_name(item).as_deref() == Some(postscript_name));
    let descriptor = unique_descriptor(matching)?;
    /* SAFETY: 配列の有効なdescriptorを用い、nullで変換を省略する。 */
    Some(unsafe { CTFont::with_font_descriptor(&descriptor, TYPEFACE_SIZE, std::ptr::null()) })
}

fn unique_descriptor<T>(mut matches: impl Iterator<Item = T>) -> Option<T> {
    let descriptor = matches.next()?;
    matches.next().is_none().then_some(descriptor)
}

fn matches_physical_font(font: &CTFont, path: &Path, name: &str) -> Option<bool> {
    /* SAFETY: 有効なCoreText fontから公開の名前とURL属性を取得する。 */
    let (descriptor, postscript) = unsafe { (font.font_descriptor(), font.post_script_name()) };
    Some(
        postscript.to_string() == name
            && descriptor_path(&descriptor)?.canonicalize().ok()? == path,
    )
}

#[cfg(test)]
mod tests {
    use super::{Face, Path, font_from_url, is_untransformed_static_font, unique_descriptor};
    use objc2_core_foundation::CGAffineTransform;

    #[test]
    fn descriptor_selection_rejects_absent_and_ambiguous_matches() {
        assert_eq!(unique_descriptor([].into_iter()), None::<u8>);
        assert_eq!(unique_descriptor([7].into_iter()), Some(7));
        assert_eq!(unique_descriptor([7, 8].into_iter()), None);
    }

    #[test]
    fn retained_static_font_rejects_a_synthetic_transform() -> Result<(), String> {
        let path = Path::new("/System/Library/Fonts/Times.ttc");
        let bytes = std::fs::read(path).map_err(|error| error.to_string())?;
        let face = Face::parse(&bytes, 0).map_err(|error| error.to_string())?;
        let font = font_from_url(path, "Times-Roman").ok_or("Times-Roman unavailable")?;
        assert!(is_untransformed_static_font(&font, &face));
        let synthetic = CGAffineTransform {
            a: 1.0,
            b: 0.0,
            c: 0.25,
            d: 1.0,
            tx: 0.0,
            ty: 0.0,
        };
        /* SAFETY: 有効なCoreText参照と変換を渡し、追加の属性は指定しない。 */
        let transformed = unsafe {
            font.copy_with_attributes(super::TYPEFACE_SIZE, std::ptr::from_ref(&synthetic), None)
        };
        assert!(!is_untransformed_static_font(&transformed, &face));
        Ok(())
    }
}
