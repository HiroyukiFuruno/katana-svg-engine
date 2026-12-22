use cssparser::{Parser, Token};
use objc2_core_foundation::{CFArray, CFLocale, CFRetained, CFString};
use resvg::usvg::fontdb::Database;
use std::sync::LazyLock;

pub(in crate::markdown::svg_rasterize) const INITIAL_GOTHIC: &str = "__krr_initial_ja_gothic";
const GOTHIC: &str = "Hiragino Kaku Gothic ProN, sans-serif";
const MINCHO: &str = "Hiragino Mincho ProN, serif";
const FIXED: &str = "Osaka-Mono, monospace";

fn preferred_japanese() -> bool {
    static JAPANESE: LazyLock<bool> = LazyLock::new(|| {
        let Some(languages) = CFLocale::preferred_languages() else {
            return false;
        };
        // SAFETY: CFLocaleCopyPreferredLanguages の各要素は言語識別子の CFString。
        let languages: CFRetained<CFArray<CFString>> =
            unsafe { CFRetained::cast_unchecked(languages) };
        languages
            .get(0)
            .is_some_and(|name| is_japanese(&name.to_string()))
    });
    *JAPANESE
}

fn is_japanese(language: &str) -> bool {
    language
        .split('-')
        .next()
        .is_some_and(|s| s.eq_ignore_ascii_case("ja"))
}

pub(super) fn resolve(family: Option<&str>, language: Option<&str>) -> Option<String> {
    if !language.map_or_else(preferred_japanese, is_japanese) {
        return None;
    }
    let Some(family) = family else {
        // Chrome の標準書体は、明示的な serif とは異なる。
        return Some(GOTHIC.to_owned());
    };
    if !family
        .as_bytes()
        .iter()
        .any(|c| matches!(c, b's' | b'S' | b'\\'))
    {
        return None;
    }
    let mut parser = Parser::new(family);
    let mut result = String::new();
    let mut start = 0;
    let mut first = true;
    while !parser.is_exhausted() {
        parser.skip_whitespace();
        let before = parser.position().byte_index();
        let token = parser.next().ok()?;
        let at_start = first;
        first = matches!(token, Token::Comma);
        if !at_start {
            continue;
        }
        let replacement = match token {
            Token::Ident(name) if name.eq_ignore_ascii_case("serif") => MINCHO,
            Token::Ident(name) if name.eq_ignore_ascii_case("sans-serif") => GOTHIC,
            Token::Ident(name) if name.eq_ignore_ascii_case("monospace") => FIXED,
            _ => continue,
        };
        let end = parser.position().byte_index();
        if parser.is_exhausted() || parser.try_parse(|p| p.expect_comma()).is_ok() {
            first = true;
            result.push_str(&family[start..before]);
            result.push_str(replacement);
            start = end;
        }
    }
    if start == 0 {
        return None;
    }
    result.push_str(&family[start..]);
    Some(result)
}

// Osaka と Osaka-Mono は同じ family を持つ。等幅の実体だけを別名で参照可能にする。
pub(in crate::markdown::svg_rasterize) fn identify_monospace(database: &mut Database) {
    let selected = database
        .faces()
        .find(|f| {
            f.post_script_name == "Osaka-Mono"
                && f.families.iter().any(|(name, _)| name == "Osaka")
                && !f.families.iter().any(|(name, _)| name == "Osaka-Mono")
        })
        .cloned();
    if let Some(mut face) = selected {
        let locale = face.families[0].1;
        face.families
            .insert(0, (face.post_script_name.clone(), locale));
        database.remove_face(face.id);
        database.push_face_info(face);
    }
}

#[cfg(test)]
#[path = "svg_rasterize_html_japanese_family_tests.rs"]
mod tests;
