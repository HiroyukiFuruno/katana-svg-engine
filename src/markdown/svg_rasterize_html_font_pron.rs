use super::HtmlFontRequest;
use super::paths::PRON_PATHS;
use super::system::platform::japanese::INITIAL_GOTHIC;
use crate::markdown::svg_rasterize::HtmlFontStyle;
use resvg::usvg::fontdb::{Database, FaceInfo, Family, Language, Source};
use std::path::Path;

const FAMILY: &str = "hiragino kaku gothic pron";
const REGULAR: &str = "HiraKakuProN-W3";
const BOLD: &str = "HiraKakuProN-W6";

pub(super) fn standard_pair(request: &HtmlFontRequest) -> Option<&'static [&'static str]> {
    if request.needs_cjk || request.needs_emoji || request.needs_unicode_fallback {
        return None;
    }
    // 明示指定の書体は同名の追加書体も含め、従来の登録済み書体検索を維持する。
    (request.families.as_slice() == [INITIAL_GOTHIC]).then_some(&PRON_PATHS)
}

fn standard_source(face: &FaceInfo, name: &str, path: &str) -> bool {
    face.post_script_name == name
        && face
            .families
            .iter()
            .any(|(f, _)| f.eq_ignore_ascii_case(FAMILY))
        && matches!(&face.source, Source::File(file) | Source::SharedFile(file, _) if file == Path::new(path))
}

pub(super) fn register_pair(database: &mut Database) -> bool {
    let mut pair = Vec::new();
    for (name, path) in [REGULAR, BOLD].iter().zip(PRON_PATHS) {
        let Some(face) = database
            .faces()
            .find(|face| standard_source(face, name, path))
        else {
            return false;
        };
        pair.push(face.clone());
    }
    for face in pair {
        database.remove_face(face.id);
        register_alias(database, face);
    }
    true
}

pub(in super::super) fn matches_weight(first: &str, face: &FaceInfo, weight: u16) -> bool {
    first == INITIAL_GOTHIC
        && matches!(
            (weight, face.weight.0, face.post_script_name.as_str()),
            (400, 300, REGULAR) | (700, 600, BOLD)
        )
}

pub(in super::super) fn paint_alias(
    face: &FaceInfo,
    style: HtmlFontStyle<'_>,
    text: &str,
) -> Option<&'static str> {
    // 行高計算には実名を残し、同じ標準書体で描ける本文だけ再探索を省く。
    if style.italic || !text.is_ascii() || !matches_weight(style.family, face, style.weight) {
        return None;
    }
    let registered = face.families.iter().any(|(name, _)| name == INITIAL_GOTHIC);
    let standard = [REGULAR, BOLD]
        .iter()
        .zip(PRON_PATHS)
        .any(|(name, path)| standard_source(face, name, path));
    (registered && standard).then_some(INITIAL_GOTHIC)
}

// 非ASCIIや混在時には元の書体指定に復元し、書体の探索順と代替を保持する。
pub(super) fn expanded(request: &HtmlFontRequest) -> Option<HtmlFontRequest> {
    if !request.families.iter().any(|f| f == INITIAL_GOTHIC) {
        return None;
    }
    let mut expanded = request.clone();
    expanded.families.retain(|f| f != INITIAL_GOTHIC);
    expanded
        .families
        .extend([FAMILY.to_owned(), "sans-serif".to_owned()]);
    expanded.families.sort_unstable();
    expanded.families.dedup();
    Some(expanded)
}

pub(super) fn register_discovered(database: &mut Database) {
    let mut discovered = members(database, FAMILY);
    if discovered.is_empty() {
        // 初期書体が未インストールなら、元の指定の第2候補（sans-serif）を選ぶ。
        discovered = members(database, database.family_name(&Family::SansSerif));
    }
    for face in discovered {
        register_alias(database, face);
    }
}

fn register_alias(database: &mut Database, mut face: FaceInfo) {
    // 行高とベースラインの補正は先頭の実名を使うため、検索用の別名は末尾に置く。
    face.families
        .push((INITIAL_GOTHIC.to_owned(), Language::English_UnitedStates));
    database.push_face_info(face);
}

fn members(database: &Database, family: &str) -> Vec<FaceInfo> {
    database
        .faces()
        .filter(|face| {
            face.families
                .iter()
                .any(|(f, _)| f.eq_ignore_ascii_case(family))
        })
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{HtmlFontRequest, INITIAL_GOTHIC, register_discovered, register_pair};
    use crate::markdown::svg_rasterize::font::platform::{PlatformFontStrategy, font_platform};
    use crate::markdown::svg_rasterize::text_shaping::{
        known_matching, macos_svg_dom_layout_ascent,
    };
    use resvg::usvg::fontdb::{Database, ID};

    fn fallback_metrics(db: &Database, id: ID) -> Option<(f32, f32, f32)> {
        let face = db.face(id)?;
        let family = &face.families.first()?.0;
        db.with_face_data(id, |bytes, index| {
            let font = rustybuzz::ttf_parser::Face::parse(bytes, index).ok()?;
            let scale = 20.0 / f32::from(font.units_per_em());
            let ascent = (f32::from(font.ascender()) * scale).round();
            let descent = (-f32::from(font.descender()) * scale).round();
            let above = font_platform().web_font_ascent(family, ascent, descent);
            let baseline = above + ((28.0 - above - descent) / 2.0).floor();
            let svg = macos_svg_dom_layout_ascent(Some(face), ascent, descent);
            Some((above + descent, baseline, svg))
        })?
    }

    #[test]
    fn missing_system_pair_keeps_the_original_sans_fallback() -> Result<(), String> {
        let mut db =
            super::super::build_html_font_db(&HtmlFontRequest::from_text("sans-serif", "a"));
        let original = known_matching(&db, "sans-serif", 400, false).ok_or("sans")?;
        assert!(!register_pair(&mut db));
        assert!(known_matching(&db, INITIAL_GOTHIC, 400, false).is_none());
        register_discovered(&mut db);
        let selected = known_matching(&db, INITIAL_GOTHIC, 400, false).ok_or("alias")?;
        let a = db.face(original).ok_or("original")?;
        let b = db.face(selected).ok_or("selected")?;
        assert_eq!(
            (&a.post_script_name, a.index),
            (&b.post_script_name, b.index)
        );
        assert_eq!(a.families.first().map(|f| f.0.as_str()), Some("Helvetica"));
        assert_eq!(
            fallback_metrics(&db, original).ok_or("original metrics")?,
            fallback_metrics(&db, selected).ok_or("alias metrics")?,
        );
        assert!(b.families.starts_with(&a.families));
        Ok(())
    }
}
