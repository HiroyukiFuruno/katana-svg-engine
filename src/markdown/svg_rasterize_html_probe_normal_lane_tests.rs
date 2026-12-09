use super::{TestResult, run_exact_probe, sha256};
use serde_json::Value;
use std::path::{Path, PathBuf};

const BASELINE_TEST: &str = "markdown::svg_rasterize::html_glyph::typeface_tests::helvetica_tests::font_metrics_tests::font_baseline_tests::baseline_cases_write_png_and_metadata";
const STAGES_TEST: &str = "markdown::svg_rasterize::tests::font_memory_tests::stages::macos_font_initialization_stages_report_time_and_rss";
#[test]
fn glyph_baseline_files_run_in_normal_lane() -> TestResult<()> {
    let directory =
        crate::markdown::svg_rasterize::probe_test_support::TempProbeDirectory::create()?;
    let output = directory.file("baseline");
    run_exact_probe(
        BASELINE_TEST,
        &[("KRR_HTML_GLYPH_BASELINE_DIAGNOSTIC_OUTPUT", &output)],
    )?;
    let report: Value = serde_json::from_slice(&std::fs::read(output.join("metadata.json"))?)?;
    let cases = report["cases"].as_array().ok_or("baseline cases missing")?;
    assert_eq!(cases.len(), 14);
    for row in cases {
        check_baseline_row(&output, row)?;
    }
    Ok(())
}

fn check_baseline_row(output: &Path, row: &Value) -> TestResult<()> {
    let name = row["case"].as_str().ok_or("case name missing")?;
    assert!(
        name.bytes()
            .all(|value| value.is_ascii_alphanumeric() || value == b'-' || value == b'_')
    );
    assert!(row["glyphCount"].as_u64().is_some_and(|count| count > 0));
    let pixels =
        image::load_from_memory(&std::fs::read(output.join(format!("{name}.png")))?)?.to_rgba8();
    assert_eq!((pixels.width(), pixels.height()), (160, 80));
    assert!(pixels.pixels().any(|pixel| pixel.0[..3] != [255, 255, 255]));
    let svg = std::fs::read(output.join(format!("{name}.svg")))?;
    assert_eq!(row["sourceSvgSha256"], sha256(&svg));
    Ok(())
}

#[test]
fn font_memory_stages_run_in_normal_lane() -> TestResult<()> {
    let marker = PathBuf::from("1");
    let output = run_exact_probe(STAGES_TEST, &[("KRR_TEST_FONT_STAGES_CHILD", &marker)])?;
    let records = String::from_utf8(output.stderr)?;
    let rows: Vec<Value> = records
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .filter(|row| row["probe"] == "html-font-stage-rss")
        .collect();
    let expected = [
        "process-start",
        "font-database",
        "font-database-memory-snapshot",
        "selected-physical-font-bytes",
        "skia-font-manager-default",
        "skia-data-copy",
        "skia-new-from-data",
        "physical-source-proof",
        "first-glyph-draw",
    ];
    let names: Vec<_> = rows.iter().map(|row| row["stage"].as_str()).collect();
    assert_eq!(names, expected.map(Some));
    for row in rows {
        assert!(row["elapsed_ns"].as_u64().is_some());
        assert!(row["rss_kib"].as_u64().is_some());
    }
    Ok(())
}
