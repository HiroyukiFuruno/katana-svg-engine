use super::super::system::platform::japanese::INITIAL_GOTHIC;
use super::super::{HtmlFontRequest, sources};
use super::admit;
use crate::markdown::svg_rasterize::{SvgRasterizeOps, text_shaping};
use resvg::usvg::fontdb::{Database, ID, Source};
use std::sync::Arc;

const FAMILY: &str = "Hiragino Kaku Gothic ProN, sans-serif";
const SAMPLE: &str = "microtask>ready>timer";

#[path = "svg_rasterize_html_font_pron_paint_tests.rs"]
mod paint;

fn origin(db: &Database, id: ID) -> Result<(std::path::PathBuf, u32, &str), String> {
    let face = db.face(id).ok_or("missing selected face")?;
    let path = match &face.source {
        Source::File(path) | Source::SharedFile(path, _) => path,
        Source::Binary(_) => return Err("expected a physical Japanese font".into()),
    };
    let file = path.canonicalize().map_err(|e| e.to_string())?;
    Ok((file, face.index, &face.post_script_name))
}

#[test]
fn pron_ascii_uses_the_same_physical_face_as_system_discovery() -> Result<(), String> {
    let request = HtmlFontRequest::from_text(INITIAL_GOTHIC, SAMPLE);
    let (db, proof) = sources::build_known_html_font_db(&request);
    let db = Arc::new(db);
    let eager = sources::build_html_font_db(&HtmlFontRequest::from_text(FAMILY, SAMPLE));
    for (weight, name) in [(400, "HiraKakuProN-W3"), (700, "HiraKakuProN-W6")] {
        let expected = text_shaping::known_matching(&eager, FAMILY, weight, false)
            .ok_or("missing installed Japanese font")?;
        let identity = origin(&eager, expected)?;
        assert_eq!(identity.2, name);
        let actual = SvgRasterizeOps::with_html_font_render_scope(|| {
            admit(&db, &proof, INITIAL_GOTHIC, SAMPLE, weight, false)
        });
        let selected = actual.ok_or_else(|| {
            let weight = eager.face(expected).map(|face| face.weight.0);
            format!("missing known {name} face for CSS weight, installed weight {weight:?}")
        })?;
        assert_eq!(identity, origin(&db, selected)?);
        assert!(proof.contains(selected) && proof.current(&db));
    }
    Ok(())
}

#[test]
fn pron_missing_or_incompatible_primary_keeps_the_normal_fallback() {
    let request = HtmlFontRequest::from_text(INITIAL_GOTHIC, SAMPLE);
    let (db, proof) = sources::build_known_html_font_db(&request);
    let db = Arc::new(db);
    SvgRasterizeOps::with_html_font_render_scope(|| {
        assert!(admit(&db, &proof, INITIAL_GOTHIC, "保存する", 400, false).is_none());
        assert!(admit(&db, &proof, INITIAL_GOTHIC, SAMPLE, 400, true).is_none());
        assert!(admit(&db, &proof, INITIAL_GOTHIC, SAMPLE, 500, false).is_none());
        assert!(admit(&db, &proof, FAMILY, SAMPLE, 400, false).is_none());
        assert!(
            admit(
                &db,
                &proof,
                "Missing, Hiragino Kaku Gothic ProN",
                SAMPLE,
                400,
                false
            )
            .is_none()
        );
    });
}

#[test]
fn pron_standard_and_bold_pixels_match_system_selection() -> Result<(), String> {
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="300" height="80">
        <text x="4" y="30" font-family="{FAMILY}" font-size="20">{SAMPLE}</text>
        <text x="4" y="60" font-family="{FAMILY}" font-size="20" font-weight="700">{SAMPLE}</text>
        </svg>"#
    );
    let request = HtmlFontRequest::from_markup(&svg);
    let db = Arc::new(sources::build_html_font_db(&request));
    let mut options = super::super::super::rasterizer_options_with_font_db(db);
    text_shaping::install_html_font_resolver(&mut options);
    let expected =
        crate::markdown::svg_rasterize::font::html::render_html_with_options(&svg, &options)?;
    let initial = SvgRasterizeOps::initial_html_font_family(Some("ja")).ok_or("no initial font")?;
    let actual = SvgRasterizeOps::with_html_font_render_scope(|| {
        SvgRasterizeOps::rasterize_html_svg(&svg.replace(FAMILY, &initial), 1.0)
            .map_err(|error| error.to_string())
    })?;
    assert_eq!(
        (actual.width, actual.height),
        (expected.width, expected.height)
    );
    assert!(actual.rgba.iter().any(|v| *v != 0));
    assert!(actual.rgba == expected.rgba);
    Ok(())
}

#[test]
fn initial_japanese_body_and_mixed_families_keep_the_eager_face() -> Result<(), String> {
    assert!(SvgRasterizeOps::initial_html_font_family(Some("en")).is_none());
    assert_eq!(
        SvgRasterizeOps::resolve_html_font_family(None, Some("ja")).as_deref(),
        Some(FAMILY)
    );
    let actual = HtmlFontRequest::from_text(INITIAL_GOTHIC, "保存abc");
    let expected = HtmlFontRequest::from_text(FAMILY, "保存abc");
    let a = sources::build_html_font_db(&actual);
    let b = sources::build_html_font_db(&expected);
    for weight in [300, 400, 500, 600, 700] {
        let old = text_shaping::known_matching(&b, FAMILY, weight, false).ok_or("old")?;
        let new = text_shaping::known_matching(&a, INITIAL_GOTHIC, weight, false).ok_or("new")?;
        assert_eq!(origin(&a, new)?, origin(&b, old)?);
    }
    Ok(())
}
