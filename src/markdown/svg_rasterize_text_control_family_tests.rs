use super::super::{html_font_runs, resolved_font_runs, selection::ordered_font_face};
use super::{matching_font_face, specified_family_faces};
use crate::markdown::svg_rasterize::font::current_process_rss_kib;
use crate::markdown::svg_rasterize::text_shaping::html_font_db_for_measured_text;
use crate::markdown::svg_rasterize::{HtmlFontStyle, SvgRasterizeOps, TextSpacingTrim};
use std::time::Instant;

const LABEL: &str = "実行";
const FAMILY: &str = "Arial, Hiragino Kaku Gothic ProN, sans-serif";

fn observe<T>(stage: &str, run: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = run();
    let elapsed = start.elapsed().as_micros();
    if let Some(rss) = current_process_rss_kib() {
        eprintln!("control-font {stage} {rss} KiB {elapsed} us");
    }
    result
}

#[test]
fn control_label_prefers_specified_face_over_system_fallback() -> Result<(), String> {
    let style = HtmlFontStyle {
        family: FAMILY,
        size: 13.333_333,
        weight: 400,
        italic: false,
        language: Some("ja"),
    };
    SvgRasterizeOps::with_html_font_render_scope(|| {
        observe("start", || ());
        let db = observe("database", || {
            html_font_db_for_measured_text(FAMILY, LABEL, style.weight, style.italic)
        });
        let base = matching_font_face(&db, FAMILY, 400, false).ok_or("Arial")?;
        let candidates = specified_family_faces(&db, FAMILY, 400, false);
        let expected = observe("specified", || {
            LABEL
                .chars()
                .map(|ch| ordered_font_face(&db, &candidates, ch).ok_or("missing glyph"))
                .collect::<Result<Vec<_>, _>>()
        })?;
        let id = *expected.first().ok_or("empty label")?;
        assert_ne!(id, base);
        assert!(expected.iter().all(|face| *face == id));
        assert_eq!(
            db.face(id).ok_or("ProN")?.post_script_name,
            "HiraKakuProN-W3"
        );
        let resolved = observe("resolved", || {
            resolved_font_runs(&db, base, FAMILY, LABEL, 400, false)
        });
        assert_eq!(resolved, [(id, LABEL.to_owned())]);
        // 明示された候補で全字を描けるので、別のネイティブ書体へ切り替えない。
        let advance = observe("native", || {
            SvgRasterizeOps::native_html_text_advance(
                LABEL,
                style,
                0.,
                None,
                TextSpacingTrim::Normal,
            )
        });
        assert_eq!(advance, None);
        let fallback = observe("fallback", || html_font_runs(&db, base, LABEL, 400, false));
        assert_eq!(
            fallback.into_iter().map(|(_, s)| s).collect::<String>(),
            LABEL
        );
        Ok(())
    })
}
