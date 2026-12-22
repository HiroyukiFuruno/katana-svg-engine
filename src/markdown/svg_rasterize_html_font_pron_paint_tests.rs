use super::{
    FAMILY, HtmlFontRequest, INITIAL_GOTHIC, SAMPLE, Source, SvgRasterizeOps, sources, text_shaping,
};
use crate::markdown::svg_rasterize::HtmlFontStyle;

#[test]
fn implicit_ascii_keeps_its_lookup_family_from_layout_to_paint() -> Result<(), String> {
    for weight in [400, 700] {
        let style = HtmlFontStyle {
            family: INITIAL_GOTHIC,
            size: 16.0,
            weight,
            italic: false,
            language: Some("ja"),
        };
        let runs = SvgRasterizeOps::with_html_font_render_scope(|| {
            SvgRasterizeOps::html_text_paint_runs(SAMPLE, style)
        })
        .ok_or("missing paint runs")?;
        let [run] = runs.as_slice() else {
            return Err("expected a single run".into());
        };
        assert_eq!(run.text, SAMPLE);
        assert_eq!(run.family, INITIAL_GOTHIC);
    }
    Ok(())
}

#[test]
fn paint_alias_requires_the_registered_standard_face_and_implicit_ascii() -> Result<(), String> {
    use crate::markdown::svg_rasterize::font::platform::{PlatformFontStrategy, font_platform};

    let style = HtmlFontStyle {
        family: INITIAL_GOTHIC,
        size: 16.0,
        weight: 400,
        italic: false,
        language: Some("ja"),
    };
    let request = HtmlFontRequest::from_text(INITIAL_GOTHIC, SAMPLE);
    let (db, _) = sources::build_known_html_font_db(&request);
    let id = text_shaping::known_matching(&db, INITIAL_GOTHIC, 400, false).ok_or("regular")?;
    let face = db.face(id).ok_or("initial face missing")?;
    let platform = font_platform();
    let original = platform.paint_family(face).ok_or("actual family missing")?;
    assert_ne!(original, INITIAL_GOTHIC);
    for (requested, text) in [
        (
            HtmlFontStyle {
                family: FAMILY,
                ..style
            },
            SAMPLE,
        ),
        (
            HtmlFontStyle {
                weight: 500,
                ..style
            },
            SAMPLE,
        ),
        (
            HtmlFontStyle {
                italic: true,
                ..style
            },
            SAMPLE,
        ),
        (style, "保存abc"),
    ] {
        assert_eq!(
            platform.paint_run_family(face, requested, text).as_ref(),
            Some(&original)
        );
    }
    let mut other = face.clone();
    other.source = Source::File("other.ttc".into());
    assert_eq!(sources::pron::paint_alias(&other, style, SAMPLE), None);
    let mut unregistered = face.clone();
    unregistered
        .families
        .retain(|(name, _)| name != INITIAL_GOTHIC);
    assert_eq!(
        sources::pron::paint_alias(&unregistered, style, SAMPLE),
        None
    );
    Ok(())
}
