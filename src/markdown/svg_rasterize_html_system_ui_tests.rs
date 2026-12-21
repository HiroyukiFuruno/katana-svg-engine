use super::{HtmlFontStyle, SvgRasterizeOps, TextSpacingTrim};
use crate::markdown::svg_rasterize::native_html_faces;
use std::sync::Arc;

const JAPANESE: &str = "一二三四";
const EXPLICIT: &str = "system-ui, Hiragino Kaku Gothic ProN, sans-serif";

fn style(size: f32, weight: u16) -> HtmlFontStyle<'static> {
    HtmlFontStyle {
        family: "system-ui, sans-serif",
        size,
        weight,
        italic: false,
        language: None,
    }
}

#[test]
fn japanese_system_ui_matches_chrome_advances() {
    SvgRasterizeOps::with_html_font_face_cache_scope(|| {
        let mut errors = Vec::new();
        for weight in [400, 700] {
            for (size, expected) in [(13.1, 52.40625), (16.0, 64.0)] {
                let style = style(size, weight);
                let width = SvgRasterizeOps::native_html_text_advance(
                    JAPANESE,
                    style,
                    0.0,
                    None,
                    TextSpacingTrim::Normal,
                );
                let paint = SvgRasterizeOps::html_text_paint_runs(JAPANESE, style)
                    .expect("missing Japanese paint run");
                let families: Vec<_> = paint.iter().map(|run| run.family.as_str()).collect();
                if !width.is_some_and(|value| (value - expected).abs() <= 1.0 / 64.0) {
                    errors.push(format!("{size}px {weight}: {width:?} {families:?}"));
                }
            }
        }
        assert!(errors.is_empty(), "{errors:?}");
    });
}

fn painted_face(alias: &str) -> String {
    let markup = format!("<text font-family=\"&quot;{alias}&quot;\">日本語</text>");
    let db = native_html_faces::apply(&markup, &Arc::new(resvg::usvg::fontdb::Database::new()));
    db.faces()
        .find(|face| face.families.iter().any(|(name, _)| name == alias))
        .expect("missing registered physical face")
        .post_script_name
        .clone()
}

#[test]
fn japanese_mixed_runs_share_the_physical_face_and_vertical_metrics() {
    SvgRasterizeOps::with_html_font_face_cache_scope(|| {
        for language in [None, Some("ja"), Some("JA-JP")] {
            for (weight, name) in [(400, "HiraKakuProN-W3"), (700, "HiraKakuProN-W6")] {
                let style = HtmlFontStyle {
                    language,
                    ..style(16.0, weight)
                };
                let runs = SvgRasterizeOps::html_text_paint_runs("日本語ABC", style).unwrap();
                assert_eq!(runs.len(), 2);
                assert_eq!(runs[0].text, "日本語");
                assert_eq!(painted_face(&runs[0].family), name);
                assert_eq!(runs[1].text, "ABC");
                let explicit = HtmlFontStyle {
                    family: EXPLICIT,
                    ..style
                };
                for text in ["縦", "日本語ABC"] {
                    let actual = SvgRasterizeOps::html_line_metrics_for_style(text, style);
                    assert!(actual.is_some());
                    assert_eq!(
                        actual,
                        SvgRasterizeOps::html_line_metrics_for_style(text, explicit)
                    );
                }
            }
        }
    });
}

#[test]
fn author_and_other_language_faces_keep_priority() {
    SvgRasterizeOps::with_html_font_face_cache_scope(|| {
        let style = style(16.0, 400);
        for language in ["en", "zh-Hans", "ko"] {
            let localized = HtmlFontStyle {
                language: Some(language),
                ..style
            };
            let runs = SvgRasterizeOps::html_text_paint_runs(JAPANESE, localized).unwrap();
            assert_eq!(runs.len(), 1);
            if language == "en" {
                assert_eq!(runs[0].family, ".Hiragino Kaku Gothic Interface");
            } else {
                assert!(!painted_face(&runs[0].family).starts_with("HiraKakuProN"));
            }
        }
        let explicit = HtmlFontStyle {
            family: "system-ui, Hiragino Mincho ProN, sans-serif",
            ..style
        };
        let runs = SvgRasterizeOps::html_text_paint_runs(JAPANESE, explicit).unwrap();
        assert_eq!(runs[0].family, "Hiragino Mincho ProN");
    });
}
