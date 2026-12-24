use super::{PRIMARY_BASELINE_CACHE, clear_primary_baseline_cache, primary_baseline};
use crate::markdown::svg_rasterize::{HtmlFontStyle, SvgRasterizeOps, font, native_html_faces};

fn baseline(family: &str, size: f32, height: f32) -> Option<f32> {
    primary_baseline(family, size, 400, false, height)
}

#[test]
fn upright_fallback_uses_the_selected_face_at_each_size() -> Result<(), String> {
    let _scope = native_html_faces::Scope::enter();
    let style = HtmlFontStyle {
        family: "Helvetica",
        size: 12.0,
        weight: 400,
        italic: false,
        language: None,
    };
    let runs = SvgRasterizeOps::html_text_paint_runs("漢", style).ok_or("no fallback")?;
    let [run] = runs.as_slice() else {
        return Err("expected one upright glyph".into());
    };
    assert_eq!(
        native_html_faces::portable_font_family(&run.family)?.as_deref(),
        Some("Hiragino Sans")
    );
    for (size, primary, selected) in [(12.0, 4.0, 5.0), (14.0, 5.0, 5.0), (16.0, 5.0, 6.0)] {
        assert_eq!(baseline(style.family, size, 0.0), Some(primary));
        assert_eq!(baseline(&run.family, size, 0.0), Some(selected));
        assert_eq!(baseline(&run.family, size, 20.0), Some(selected + 10.0));
    }
    Ok(())
}

#[test]
fn nested_frames_resolve_their_own_face_and_forget_expired_aliases() -> Result<(), String> {
    clear_primary_baseline_cache();
    let db = font::html_font_db_for_text("Helvetica", "A漢");
    let register = |name: &str| {
        let face = db
            .faces()
            .find(|face| face.post_script_name == name)
            .ok_or(name.to_owned())?;
        native_html_faces::register(face, None).ok_or_else(|| name.to_owned())
    };
    let outer = native_html_faces::Scope::enter();
    let alias = register("HiraginoSans-W3")?;
    assert_eq!(baseline(&alias, 12.0, 0.0), Some(5.0));
    assert_eq!(baseline(&format!("{alias}-missing"), 12.0, 0.0), None);
    {
        let _inner = native_html_faces::Scope::enter();
        assert_eq!(register("Helvetica")?, alias);
        assert_eq!(baseline(&alias, 12.0, 0.0), Some(4.0));
    }
    assert_eq!(baseline(&alias, 12.0, 0.0), Some(5.0));
    drop(outer);
    assert_eq!(baseline(&alias, 12.0, 0.0), None);
    PRIMARY_BASELINE_CACHE.with(|cache| assert!(cache.borrow().is_empty()));
    Ok(())
}
