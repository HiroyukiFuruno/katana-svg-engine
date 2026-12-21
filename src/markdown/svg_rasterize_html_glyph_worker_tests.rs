use super::super::SvgRasterizeOps;
use katana_render_support::process::ProcessService;
use std::error::Error;

const CHILD: &str = "KATANA_STANDALONE_FONT_MGR_CHILD";
const COMPLETED: &str = "STANDALONE_FONT_MANAGER_FINISHED";
const CASE: &str =
    "markdown::svg_rasterize::html_glyph::worker::standalone_text_releases_font_manager_objects";

#[test]
fn standalone_text_releases_font_manager_objects() -> Result<(), Box<dyn Error>> {
    if std::env::var_os(CHILD).is_some() {
        for text in ["loaded", "日本語"] {
            let svg = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="160" height="32"><text x="2" y="24" font-family="Hiragino Kaku Gothic ProN" font-size="20">{text}</text></svg>"#
            );
            let first = SvgRasterizeOps::rasterize_html_svg(&svg, 1.0)?;
            let again = SvgRasterizeOps::rasterize_html_svg(&svg, 1.0)?;
            let (pixels, remainder) = first.rgba.as_chunks::<{ super::RGBA_CHANNELS }>();
            assert!(remainder.is_empty());
            assert!(pixels.iter().any(|pixel| pixel[super::ALPHA_CHANNEL] != 0));
            assert_eq!(first.rgba, again.rgba);
        }
        println!("{COMPLETED}");
        return Ok(());
    }

    // 初回の列挙を他の描画やGUIの一時オブジェクト管理から切り離す。
    let child = ProcessService::create_command(std::env::current_exe()?)
        .args(["--exact", CASE, "--nocapture"])
        .env(CHILD, "1")
        .env("OBJC_DEBUG_MISSING_POOLS", "YES")
        .output()?;
    let output = String::from_utf8_lossy(&child.stdout);
    let warnings = String::from_utf8_lossy(&child.stderr)
        .matches("no pool in place")
        .count();
    assert!(
        child.status.success() && output.contains(COMPLETED),
        "{output}"
    );
    assert_eq!(warnings, 0, "standalone font manager initialization");
    Ok(())
}
