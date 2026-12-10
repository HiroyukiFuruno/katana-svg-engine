use resvg::usvg::{
    self,
    fontdb::{self, ID},
};
use std::sync::Arc;

pub(in super::super::super) fn html_styled_selector() -> usvg::StyledFallbackSelectionFn<'static> {
    Box::new(move |font, character, excluded, database| {
        match select_styled(font, character, excluded, database) {
            Ok(selected) => selected,
            Err(()) => {
                log::warn!("SVG fallback cache unavailable; selecting with uncached font data");
                select_styled_uncached(font, character, excluded, database)
            }
        }
    })
}

fn select_styled_uncached(
    font: &usvg::Font,
    character: char,
    excluded: &[ID],
    database: &Arc<fontdb::Database>,
) -> Option<ID> {
    let base = *excluded.first()?;
    super::super::super::font::matching_fallback_with_request(
        database,
        base,
        character,
        font,
        |face, glyph| {
            if excluded.contains(&face) {
                return Some(false);
            }
            super::super::probe::stock_probe(database, face, glyph).ok()
        },
    )
    .0
}

fn select_styled(
    font: &usvg::Font,
    character: char,
    excluded: &[ID],
    database: &Arc<fontdb::Database>,
) -> Result<Option<ID>, ()> {
    let Some(base) = excluded.first().and_then(|id| database.face(*id)) else {
        return Ok(None);
    };
    let (selected, cacheable) = super::super::super::font::matching_fallback_with_request(
        database,
        base.id,
        character,
        font,
        |face_id, glyph| {
            if excluded.contains(&face_id) {
                return Some(false);
            }
            super::super::has_char(database, face_id, glyph).ok()
        },
    );
    if !cacheable {
        return Err(());
    }
    if let Some(face) = selected.and_then(|id| database.face(id)) {
        super::log_fallback(base, face);
    }
    Ok(selected)
}

#[cfg(test)]
mod tests {
    use super::html_styled_selector;
    use resvg::usvg::{self, fontdb::Database};
    use std::sync::Arc;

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
        let options = usvg::Options {
            fontdb: Arc::clone(&database),
            ..usvg::Options::default()
        };
        let tree = usvg::Tree::from_str(
            "<svg xmlns='http://www.w3.org/2000/svg'><text id='run' font-family='Noto Sans'>A</text></svg>",
            &options,
        )
        .map_err(|error| error.to_string())?;
        let font = match tree.node_by_id("run") {
            Some(usvg::Node::Text(text)) => text
                .chunks()
                .first()
                .and_then(|chunk| chunk.spans().first())
                .map(|span| span.font().clone())
                .ok_or("fixture font missing")?,
            _ => return Err("fixture text missing".to_owned()),
        };
        let styled = html_styled_selector();
        let selected = styled(&font, 'A', &[base], &mut database);
        assert_eq!(selected, Some(candidate));
        Ok(())
    }
}
