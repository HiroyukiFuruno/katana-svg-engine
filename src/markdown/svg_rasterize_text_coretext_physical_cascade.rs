use crate::markdown::svg_rasterize::coretext_descriptor::descriptor_path;
use crate::markdown::svg_rasterize::text_shaping::eligible_immutable_system_path;
use objc2_core_foundation::{CFArray, CFRetained, CFType};
use objc2_core_text::{CTFont, CTFontDescriptor};
use std::{cell::OnceCell, ptr::NonNull};

const MAX_CANDIDATES: usize = 32;
type Descriptors = CFRetained<CFArray<CFType>>;

#[derive(Default)]
pub(super) struct PhysicalCascade {
    descriptors: OnceCell<Option<Descriptors>>,
}

impl PhysicalCascade {
    pub(super) fn for_base(base: &CTFont, language: Option<&str>) -> Option<Self> {
        (language.is_none() && is_static_system_font(base)).then(Self::default)
    }

    #[cfg(test)]
    pub(super) fn select(&self, base: &CTFont, character: char) -> Option<CFRetained<CTFont>> {
        self.select_with_cache(base, character, None)
    }

    pub(super) fn select_with_cache(
        &self,
        base: &CTFont,
        character: char,
        cache: Option<&CascadeCache>,
    ) -> Option<CFRetained<CTFont>> {
        let unit = east_asian_unit(character)?;
        if glyph(base, unit).is_some() {
            return None;
        }
        let list = self
            .descriptors
            .get_or_init(|| default_descriptors(base))
            .as_ref()?;
        /* SAFETY: 基準書体はCoreTextが作成した有効な参照。 */
        let size = unsafe { base.size() };
        let check_coverage =
            crate::markdown::svg_rasterize::text_shaping::scope::font_coverage_budget::take();
        let key = proof::SelectionKey(unit, size.to_bits(), check_coverage);
        if let Some(selected) = cache.and_then(|cache| cache.get(list, key)) {
            return Some(selected);
        }
        let mut prefix = cache.map(|_| Vec::new());
        for index in 0..list.len().min(MAX_CANDIDATES) {
            let descriptor = list.get(index)?.downcast::<CTFontDescriptor>().ok()?;
            let observation = prefix
                .as_ref()
                .and_then(|_| proof::Observed::new(&descriptor));
            if check_coverage && partial_cmap::excludes(&descriptor, unit) == Some(true) {
                proof::append(&mut prefix, observation, None);
                continue;
            }
            /* SAFETY: 型検査した書体記述子と、基準書体と同じサイズを用いる。 */
            let font = unsafe { CTFont::with_font_descriptor(&descriptor, size, std::ptr::null()) };
            proof::append(&mut prefix, observation, Some(&font));
            if glyph(&font, unit).is_some() {
                /* WHY: 最初の候補が合成書体や可変書体なら、候補を飛ばさずCoreTextへ戻す。 */
                if !is_static_system_font(&font) {
                    return None;
                }
                if let (Some(cache), Some(prefix)) = (cache, prefix) {
                    cache.store(key, prefix, font.clone());
                }
                return Some(font);
            }
        }
        None
    }
}

#[path = "svg_rasterize_text_coretext_partial_cmap.rs"]
mod partial_cmap;
#[path = "svg_rasterize_text_coretext_cascade_cache.rs"]
mod proof;
pub(in crate::markdown::svg_rasterize) use proof::CascadeCache;
fn default_descriptors(base: &CTFont) -> Option<Descriptors> {
    // SAFETY: CoreTextの既定言語と、CFTypeの配列として公開される戻り値を使う。
    let list = unsafe { base.default_cascade_list_for_languages(None) }?;
    Some(unsafe { CFRetained::cast_unchecked(list) })
}

fn is_static_system_font(font: &CTFont) -> bool {
    // SAFETY: 書体と記述子の取得に有効なCoreText参照を使う。
    let (descriptor, axes) = unsafe { (font.font_descriptor(), font.variation_axes()) };
    if axes.is_some_and(|axes| !axes.is_empty()) {
        return false;
    }
    descriptor_path(&descriptor).is_some_and(|path| {
        let Ok(metadata) = path.metadata() else {
            return false;
        };
        eligible_immutable_system_path(&path, metadata.len()).unwrap_or(false)
    })
}

fn east_asian_unit(character: char) -> Option<u16> {
    match character {
        '\u{3041}'..='\u{3096}'
        | '\u{30a1}'..='\u{30fa}'
        | '\u{3400}'..='\u{4dbf}'
        | '\u{4e00}'..='\u{9fff}'
        | '\u{ac00}'..='\u{d7a3}' => Some(character as u16),
        _ => None,
    }
}

fn glyph(font: &CTFont, unit: u16) -> Option<u16> {
    let mut glyph = 0;
    // SAFETY: 入力と出力に1要素ずつの有効な領域を渡す。
    let found = unsafe {
        font.glyphs_for_characters(NonNull::from_ref(&unit), NonNull::from_mut(&mut glyph), 1)
    };
    (found && glyph != 0).then_some(glyph)
}

#[cfg(test)]
mod tests {
    use super::super::super::{actual_font_metadata_for, explicit_variations};
    use super::super::{
        NativeHtmlFallbackBase, NativeHtmlFallbackQuery, fallback_for_string_with_language,
    };
    use super::*;
    use objc2_core_foundation::CFString;
    use objc2_core_text::CTFontOrientation;
    use resvg::usvg::fontdb::Database;

    #[test]
    fn file_backed_query_matches_coretext_identity_and_glyph()
    -> Result<(), Box<dyn std::error::Error>> {
        /* WHY: frame quota外の直接呼出しは従来のCoreText選択を維持する。 */
        assert!(!crate::markdown::svg_rasterize::text_shaping::scope::font_coverage_budget::take());
        let compared = [
            ("/System/Library/Fonts/Times.ttc", "Times-Roman"),
            ("/System/Library/Fonts/Supplemental/Arial.ttf", "ArialMT"),
        ]
        .into_iter()
        .try_fold(0, |total, (path, name)| {
            compare_file_backed_font(path, name).map(|count| total + count)
        })?;
        assert!(compared > 0);
        Ok(())
    }

    fn compare_file_backed_font(
        path: &str,
        name: &str,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let mut database = Database::new();
        database.load_font_file(path)?;
        let id = database
            .faces()
            .find(|face| face.post_script_name == name)
            .ok_or("physical base font missing")?
            .id;
        [
            None,
            Some("ja"),
            Some("zh-Hans"),
            Some("zh-Hant"),
            Some("ko"),
            Some("en"),
        ]
        .into_iter()
        .try_fold(0, |total, language| {
            compare_language(&database, id, language).map(|count| total + count)
        })
    }

    fn compare_language(
        database: &Database,
        id: resvg::usvg::fontdb::ID,
        language: Option<&str>,
    ) -> Result<usize, Box<dyn std::error::Error>> {
        let query = NativeHtmlFallbackQuery::new(
            NativeHtmlFallbackBase::FileBackedSelectedFace { database, id },
            16.0,
            400,
            language,
        )
        .ok_or("file-backed fallback query unavailable")?;
        assert_eq!(query.physical_cascade.is_some(), language.is_none());
        let language = language.map(CFString::from_str);
        ['装', '裝', 'を', '語', '韓']
            .into_iter()
            .try_fold(0, |total, character| {
                compare_character(&query, language.as_deref(), character)
                    .map(|selected| total + usize::from(selected))
            })
    }

    fn compare_character(
        query: &NativeHtmlFallbackQuery,
        language: Option<&CFString>,
        character: char,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let reference = fallback_for_string_with_language(&query.base, character, language);
        let selected = query
            .select(character)
            .ok_or("native fallback unavailable")?;
        assert_same_face(&selected.font, &reference, character as u16)?;
        Ok(query
            .physical_cascade
            .as_ref()
            .and_then(|cascade| cascade.select(&query.base, character))
            .is_some())
    }

    #[test]
    fn bounded_coverage_preserves_the_file_backed_cascade() -> Result<(), Box<dyn std::error::Error>>
    {
        let path = "/System/Library/Fonts/Supplemental/Arial.ttf";
        let mut database = Database::new();
        database.load_font_file(path)?;
        let id = database
            .faces()
            .find(|face| face.post_script_name == "ArialMT")
            .ok_or("Arial physical base font missing")?
            .id;
        let query = NativeHtmlFallbackQuery::new(
            NativeHtmlFallbackBase::FileBackedSelectedFace {
                database: &database,
                id,
            },
            16.0,
            400,
            None,
        )
        .ok_or("file-backed fallback query unavailable")?;

        crate::markdown::svg_rasterize::HtmlFontFrameCache::default().with_frame(|| {
            for character in ['装', '裝', 'を', '語', '韓'] {
                let reference = fallback_for_string_with_language(&query.base, character, None);
                let actual = query
                    .select(character)
                    .ok_or("native fallback unavailable after coverage check")?;
                assert_same_face(&actual.font, &reference, character as u16)?;
            }
            Ok(())
        })
    }

    fn assert_same_face(
        selected: &CTFont,
        reference: &CTFont,
        character: u16,
    ) -> Result<(), &'static str> {
        let expected =
            actual_font_metadata_for(reference).ok_or("reference face identity missing")?;
        let actual = actual_font_metadata_for(selected).ok_or("selected face identity missing")?;
        assert_eq!(actual.canonical_path, expected.canonical_path);
        assert_eq!(actual.post_script_name, expected.post_script_name);
        assert_eq!(
            explicit_variations(selected),
            explicit_variations(reference)
        );
        let selected_glyph = glyph(selected, character).ok_or("selected glyph missing")?;
        assert_eq!(Some(selected_glyph), glyph(reference, character));
        assert_same_geometry(selected, reference, selected_glyph);
        Ok(())
    }

    #[test]
    fn character_covered_by_base_keeps_coretext_selection() -> Result<(), &'static str> {
        let name = CFString::from_str("HiraginoSans-W3");
        // SAFETY: 有効な書体名、正のサイズ、identity transformを使う。
        let base = unsafe { CTFont::with_name(&name, 16.0, std::ptr::null()) };
        let cascade = PhysicalCascade::for_base(&base, None).ok_or("system font unavailable")?;
        assert!(glyph(&base, '装' as u16).is_some());
        assert!(cascade.select(&base, '装').is_none());
        Ok(())
    }

    fn assert_same_geometry(selected: &CTFont, reference: &CTFont, glyph: u16) {
        let unit = NonNull::from_ref(&glyph);
        // SAFETY: glyphの入力は1件。advance配列と変換行列のnullは省略を表す。
        unsafe {
            let orientation = CTFontOrientation::Horizontal;
            assert_eq!(
                selected.advances_for_glyphs(orientation, unit, std::ptr::null_mut(), 1),
                reference.advances_for_glyphs(orientation, unit, std::ptr::null_mut(), 1),
            );
            assert!(
                selected.path_for_glyph(glyph, std::ptr::null())
                    == reference.path_for_glyph(glyph, std::ptr::null())
            );
        }
    }

    #[test]
    fn physical_cascade_leaves_combining_and_supplementary_characters_to_coretext() {
        for character in ['\u{3099}', '\u{309a}', '\u{fe0f}', '𠀀', '🙂', '。'] {
            assert!(east_asian_unit(character).is_none());
        }
        assert_eq!(east_asian_unit('装'), Some(0x88c5));
    }
}
