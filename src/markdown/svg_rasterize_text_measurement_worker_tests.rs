use super::SvgRasterizeOps;
use katana_render_support::process::ProcessService;
use std::error::Error;

const CHILD: &str = "KATANA_SVG_WORKER_FONT_CHILD";
const COMPLETED: &str = "SVG_WORKER_FONT_FINISHED";
const CASE: &str = "markdown::svg_rasterize::measurement_api::worker::svg_font_measurements_release_worker_objects";

#[test]
fn svg_font_measurements_release_worker_objects() -> Result<(), Box<dyn Error>> {
    if std::env::var_os(CHILD).is_some() {
        let first = measurements()?;
        assert!(first.0 > 0.0);
        assert_eq!(measurements()?, first);
        println!("{COMPLETED} {first:?}");
        return Ok(());
    }

    // 初回のCoreText初期化を他のテストと共有せず、GUIのないワーカーで検査する。
    let child = ProcessService::create_command(std::env::current_exe()?)
        .args(["--exact", CASE, "--nocapture"])
        .env(CHILD, "1")
        .env("OBJC_DEBUG_MISSING_POOLS", "YES")
        .output()?;
    let stdout = String::from_utf8_lossy(&child.stdout);
    let stderr = String::from_utf8_lossy(&child.stderr);
    assert!(child.status.success(), "{stdout}\n{stderr}");
    assert!(stdout.contains(COMPLETED), "{stdout}");
    assert!(!stderr.contains("no pool in place"), "{stdout}\n{stderr}");
    Ok(())
}

type Measurements = (f32, Option<f32>, Option<f32>);

fn measurements() -> Result<Measurements, Box<dyn Error>> {
    let metrics =
        SvgRasterizeOps::measure_svg_text_metrics("日本語 AV", "Helvetica", 16.0, 400, false)?;
    let parts = ["日本語 ".to_owned(), "AV".to_owned()];
    let fragments =
        SvgRasterizeOps::measure_svg_fragment_layout(&parts, "Helvetica", 16.0, 400, false)?;
    let height = SvgRasterizeOps::measure_svg_font_x_height("Helvetica", 16.0, 400, false)?;
    Ok((
        metrics.advance,
        fragments.map(|layout| layout.metrics.advance),
        height,
    ))
}
