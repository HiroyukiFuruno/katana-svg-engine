use super::FaceMetricScope;
use crate::markdown::svg_rasterize::font_file_fixture::FONT_BYTES;
use resvg::usvg::fontdb::Database;

const FONT_SIZE: f32 = 16.0;

#[test]
fn linux_invalid_face_metric_is_recorded_without_legacy_fallback() -> Result<(), String> {
    let mut database = Database::new();
    database.load_font_data(FONT_BYTES.to_vec());
    let id = database.faces().next().ok_or("fixture face missing")?.id;
    let detail = FaceMetricScope::new(true);

    for detail in [None, Some(&detail)] {
        assert_eq!(
            super::resolve_face_line_metrics(Err(()), &database, id, FONT_SIZE, detail),
            None
        );
    }
    Ok(())
}

#[test]
fn normal_line_height_uses_the_measured_font_ascent() -> Result<(), String> {
    let family = "Noto Sans";
    let (ascent, _) = super::html_line_metrics("Noto", family, FONT_SIZE, 400, false)
        .ok_or("bundled font should be measurable")?;

    assert_eq!(
        super::html_text_baseline_for_text("Noto", family, FONT_SIZE, 400, false, 22.0, true),
        Some(ascent)
    );
    Ok(())
}

#[test]
fn line_metrics_reject_a_face_with_no_family_name() -> Result<(), String> {
    let mut database = Database::new();
    database.load_font_data(FONT_BYTES.to_vec());
    let mut face = database
        .faces()
        .next()
        .ok_or("fixture face missing")?
        .clone();
    face.families.clear();
    let id = database.push_face_info(face);

    assert_eq!(
        super::observed_line_metrics_for_face(&database, id, FONT_SIZE, false),
        None
    );
    Ok(())
}
