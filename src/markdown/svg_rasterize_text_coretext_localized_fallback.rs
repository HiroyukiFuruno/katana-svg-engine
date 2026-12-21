use super::{NativeHtmlFallback, explicit_variations, full_range, named_base_font, valid_size};
use crate::markdown::svg_rasterize::font::platform::{
    INTERFACE_BOLD_WEIGHT, PlatformFontStrategy, font_platform,
};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_core_text::{CTFont, CTFontUIFontType};
use resvg::usvg::fontdb::{Database, ID};
use std::cell::OnceCell;

#[path = "svg_rasterize_text_coretext_physical_cascade.rs"]
mod physical_cascade;
pub(in crate::markdown::svg_rasterize) use physical_cascade::CascadeCache;
use physical_cascade::PhysicalCascade;

const NORMAL_FONT_WEIGHT: u16 = 400;
type WebFace = (&'static str, CFRetained<CTFont>);

pub(in crate::markdown::svg_rasterize) enum NativeHtmlFallbackBase<'a> {
    SystemUi,
    FileBackedSelectedFace { database: &'a Database, id: ID },
}

pub(in crate::markdown::svg_rasterize) struct NativeHtmlFallbackQuery {
    base: CFRetained<CTFont>,
    language: Option<CFRetained<CFString>>,
    physical_cascade: Option<PhysicalCascade>,
    web_face: OnceCell<Option<WebFace>>,
}

impl NativeHtmlFallbackQuery {
    #[cfg(test)]
    pub(in crate::markdown::svg_rasterize) fn new(
        base: NativeHtmlFallbackBase<'_>,
        size: f64,
        weight: u16,
        effective_lang: Option<&str>,
    ) -> Option<Self> {
        Self::new_with_face_cache(base, size, weight, effective_lang, None)
    }

    pub(in crate::markdown::svg_rasterize) fn new_with_face_cache(
        base: NativeHtmlFallbackBase<'_>,
        size: f64,
        weight: u16,
        effective_lang: Option<&str>,
        cache: Option<&super::FaceIndexCache>,
    ) -> Option<Self> {
        let effective_lang = effective_lang.filter(|value| !value.is_empty());
        let language = effective_lang.map(CFString::from_str);
        let file_backed = matches!(base, NativeHtmlFallbackBase::FileBackedSelectedFace { .. });
        let base = native_html_base_font(base, size, weight, language.as_deref(), cache)?;
        let physical_cascade = file_backed
            .then(|| PhysicalCascade::for_base(&base, effective_lang))
            .flatten();
        Some(Self {
            base,
            language,
            physical_cascade,
            web_face: OnceCell::new(),
        })
    }

    #[cfg(test)]
    pub(in crate::markdown::svg_rasterize) fn select(
        &self,
        character: char,
    ) -> Option<NativeHtmlFallback> {
        self.select_with_cache(character, None)
    }

    pub(in crate::markdown::svg_rasterize) fn select_with_cache(
        &self,
        character: char,
        cache: Option<&CascadeCache>,
    ) -> Option<NativeHtmlFallback> {
        let font = self
            .physical_cascade
            .as_ref()
            .and_then(|cascade| cascade.select_with_cache(&self.base, character, cache))
            .unwrap_or_else(|| {
                fallback_for_string_with_language(&self.base, character, self.language.as_deref())
            });
        Some(NativeHtmlFallback {
            explicit_variations: explicit_variations(&font)?,
            font,
        })
    }

    pub(in crate::markdown::svg_rasterize) fn html_system_face(
        &self,
        selected: &CTFont,
        language: Option<&str>,
    ) -> Option<NativeHtmlFallback> {
        // SAFETY: 選択済みのCoreText書体から正式名を取得する。
        let postscript = unsafe { selected.post_script_name() };
        let name = font_platform().html_system_ui_substitute(language, &postscript.to_string())?;
        let (stored, font) = self
            .web_face
            .get_or_init(|| {
                let requested = CFString::from_str(name);
                // SAFETY: この照会の基準書体と同じサイズで、変換行列は指定しない。
                let font =
                    unsafe { CTFont::with_name(&requested, self.base.size(), std::ptr::null()) };
                // CoreTextは未インストールの書体にも代替を返すため、正式名の一致が必要。
                (unsafe { font.post_script_name() } == requested).then_some((name, font))
            })
            .as_ref()?;
        if *stored != name {
            return None;
        }
        Some(NativeHtmlFallback {
            explicit_variations: explicit_variations(font)?,
            font: font.clone(),
        })
    }
}

#[cfg(test)]
pub(in crate::markdown::svg_rasterize) fn native_html_fallback(
    base: NativeHtmlFallbackBase<'_>,
    character: char,
    size: f64,
    weight: u16,
    effective_lang: Option<&str>,
) -> Option<NativeHtmlFallback> {
    NativeHtmlFallbackQuery::new(base, size, weight, effective_lang)?.select(character)
}

fn native_html_base_font(
    base: NativeHtmlFallbackBase<'_>,
    size: f64,
    weight: u16,
    language: Option<&CFString>,
    cache: Option<&super::FaceIndexCache>,
) -> Option<CFRetained<CTFont>> {
    valid_size(size)?;
    match base {
        NativeHtmlFallbackBase::SystemUi => system_ui_font(size, weight, language),
        NativeHtmlFallbackBase::FileBackedSelectedFace { database, id } => {
            named_base_font(database, id, size, cache)
        }
    }
}

fn system_ui_font(
    size: f64,
    weight: u16,
    language: Option<&CFString>,
) -> Option<CFRetained<CTFont>> {
    let kind = match weight {
        NORMAL_FONT_WEIGHT => CTFontUIFontType::System,
        INTERFACE_BOLD_WEIGHT => CTFontUIFontType::EmphasizedSystem,
        _ => return None,
    };
    /* WHY: UI種別をCoreTextへ渡し、OSごとの実際のsystem-uiを選ばせる。 */
    unsafe { CTFont::new_ui_font_for_language(kind, size, language) }
}

fn fallback_for_string_with_language(
    font: &CTFont,
    character: char,
    language: Option<&CFString>,
) -> CFRetained<CTFont> {
    let text = CFString::from_str(&character.to_string());
    let range = full_range(&text);
    /* WHY: languageはHTML側で確定したものだけをCoreText fallbackへ渡す。 */
    unsafe { font.for_string_with_language(&text, range, language) }
}
