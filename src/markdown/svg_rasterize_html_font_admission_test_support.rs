use super::{
    DiscoveryMode, HtmlFontRequest, decision_observer,
    generic_sans_face_comparison::{assert_same_face, metrics},
    html_font_db_for_text, measured_database, sources,
};
use crate::markdown::svg_rasterize::text_shaping;
use resvg::usvg::fontdb::{Database, Family};

const TEXT: &str = "Open linked page";

const REGULAR_FONT_WEIGHT: u16 = 400;

/// Keeps the cache warm-up and decision-observer contract inside the font owner.
#[cfg(any(test, feature = "test-support"))]
pub fn with_known_arial_interaction<T>(
    action: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let _ = html_font_db_for_text("Arial", "Toggle panel");
    assert_eq!(
        measured_database("Arial", "Toggle panel", REGULAR_FONT_WEIGHT, false)
            .key
            .discovery,
        DiscoveryMode::Eager
    );
    let observer = decision_observer::Scope::enter();
    let result = action()?;
    let decision = observer
        .records()
        .into_iter()
        .find(|decision| {
            decision.family == "Arial"
                && decision.text == "Toggle panel"
                && decision.weight == REGULAR_FONT_WEIGHT
                && !decision.italic
        })
        .ok_or_else(|| "initial interaction layout did not record Arial button text".to_string())?;
    assert_eq!(decision.key.discovery, DiscoveryMode::KnownOnly);
    assert_eq!(
        decision.key.request,
        HtmlFontRequest::from_text("Arial", "Toggle panel")
    );
    assert!(decision.database.upgrade().is_some());
    Ok(result)
}

fn initial_generic_decision(
    records: &[decision_observer::Decision],
) -> Result<&decision_observer::Decision, String> {
    records
        .iter()
        .find(|decision| {
            decision.family == "sans-serif"
                && decision.text == TEXT
                && decision.weight == REGULAR_FONT_WEIGHT
                && !decision.italic
        })
        .ok_or_else(|| {
            "actual initial link layout did not record the fixture generic family".to_string()
        })
}

fn assert_initial_generic_face(
    database: &Database,
    decision: &decision_observer::Decision,
    eager: &Database,
) -> Result<(), String> {
    assert_eq!(
        database.family_name(&Family::SansSerif),
        sources::configured_html_sans_serif_family()
    );
    let selected =
        text_shaping::known_matching(database, &decision.family, decision.weight, decision.italic)
            .ok_or("actual generic selected face missing")?;
    let eager_id =
        text_shaping::known_matching(eager, &decision.family, decision.weight, decision.italic)
            .ok_or("actual fixture eager selected face missing")?;
    assert_same_face(database, selected, eager, eager_id)?;
    assert_eq!(metrics(database, selected)?, metrics(eager, eager_id)?);
    Ok(())
}

fn print_font_decisions(records: &[decision_observer::Decision]) {
    for (sequence, decision) in records.iter().enumerate() {
        println!(
            "KRR_FONT_DECISION {}",
            serde_json::json!({
                "sequence": sequence, "text": decision.text, "family": decision.family,
                "weight": decision.weight, "italic": decision.italic,
                "requestFamilies": decision.key.request.families, "needsCjk": decision.key.request.needs_cjk,
                "needsEmoji": decision.key.request.needs_emoji, "needsUnicodeFallback": decision.key.request.needs_unicode_fallback,
                "discovery": format!("{:?}", decision.key.discovery),
            })
        );
    }
}

pub fn with_known_generic_sans_interaction<T>(
    start: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    let eager = html_font_db_for_text("sans-serif", TEXT);
    let observer = decision_observer::Scope::enter();
    let result = start()?;
    let records = observer.records();
    let decision = initial_generic_decision(&records)?;
    assert_eq!(decision.key.discovery, DiscoveryMode::KnownOnly);
    assert_eq!(
        decision.key.request,
        HtmlFontRequest::from_text("sans-serif", TEXT)
    );
    let database = decision
        .database
        .upgrade()
        .ok_or("generic selected database was released")?;
    assert_initial_generic_face(&database, decision, &eager)?;
    Ok(result)
}

pub fn with_cold_interaction_decisions<T>(
    start: impl FnOnce() -> Result<T, String>,
) -> Result<(T, usize), String> {
    let observer = decision_observer::Scope::enter();
    let result = start()?;
    let records = observer.records();
    if records.is_empty() {
        return Err("cold initial fixture produced no font decision records".to_string());
    }
    print_font_decisions(&records);
    Ok((result, records.len()))
}

#[cfg(test)]
#[test]
fn initial_generic_decision_rejects_an_empty_observation() {
    assert_eq!(
        initial_generic_decision(&[]).err().as_deref(),
        Some("actual initial link layout did not record the fixture generic family")
    );
}
