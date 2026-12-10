use super::html_styled_selector;
use resvg::usvg::{self, fontdb::Database};
use std::sync::Arc;

fn requested_font(database: &Arc<Database>) -> Result<usvg::Font, String> {
    let options = usvg::Options {
        fontdb: Arc::clone(database),
        ..usvg::Options::default()
    };
    let tree = usvg::Tree::from_str(
        "<svg xmlns='http://www.w3.org/2000/svg'><text id='run' font-family='Noto Sans'>A</text></svg>",
        &options,
    )
    .map_err(|error| error.to_string())?;
    match tree.node_by_id("run") {
        Some(usvg::Node::Text(text)) => text
            .chunks()
            .first()
            .and_then(|chunk| chunk.spans().first())
            .map(|span| span.font().clone())
            .ok_or_else(|| "fixture font missing".to_owned()),
        _ => Err("fixture text missing".to_owned()),
    }
}

#[test]
fn styled_selector_logs_and_returns_a_real_fallback_face() -> Result<(), String> {
    let mut database = Database::new();
    let fixture = crate::markdown::svg_rasterize::font_file_fixture::FONT_BYTES;
    database.load_font_data(fixture.to_vec());
    let base = database
        .faces()
        .next()
        .ok_or("base fixture face missing")?
        .id;
    database.load_font_data(fixture.to_vec());
    let candidate = database
        .faces()
        .last()
        .ok_or("candidate fixture face missing")?
        .id;
    assert_ne!(base, candidate);
    let mut database = Arc::new(database);
    let font = requested_font(&database)?;
    let styled = html_styled_selector();
    let selected = styled(&font, 'A', &[base], &mut database);
    assert_eq!(selected, Some(candidate));
    Ok(())
}

#[test]
fn styled_selector_returns_none_when_only_the_excluded_face_is_available() -> Result<(), String> {
    let mut database = Database::new();
    database.load_font_data(crate::markdown::svg_rasterize::font_file_fixture::FONT_BYTES.to_vec());
    let base = database
        .faces()
        .next()
        .ok_or("base fixture face missing")?
        .id;
    let mut database = Arc::new(database);
    let font = requested_font(&database)?;
    let styled = html_styled_selector();
    assert_eq!(styled(&font, 'A', &[base], &mut database), None);
    Ok(())
}
