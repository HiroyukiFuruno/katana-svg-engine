use super::fallback::html_font_runs;
use super::family_scope_cache::{self, MAX_CONTEXT_CHARS as MAX_SELECTED_FONT_MEMO_ENTRIES};
use super::font::{append_font_run, with_reusable_stamp_batch};
use resvg::usvg::fontdb::{Database, ID};
use std::{collections::HashMap, sync::Arc};

#[path = "svg_rasterize_text_family_candidates.rs"]
pub(super) mod candidates;
#[cfg(test)]
use super::font::{cached_font_has_char_with_generation, matching_font_face};
#[path = "svg_rasterize_text_family_selection.rs"]
mod selection;
use candidates::family_candidates;
#[cfg(all(test, target_os = "macos"))]
use selection::ordered_font_face;
#[cfg(test)]
use selection::select_font_face;

pub(super) fn resolved_font_runs(
    database: &Arc<Database>,
    base: ID,
    family: &str,
    text: &str,
    weight: u16,
    italic: bool,
) -> Vec<(ID, String)> {
    with_reusable_stamp_batch(|| {
        resolve_font_runs_once(database, base, family, text, weight, italic)
    })
}

fn resolve_font_runs_once(
    database: &Arc<Database>,
    base: ID,
    family: &str,
    text: &str,
    weight: u16,
    italic: bool,
) -> Vec<(ID, String)> {
    if let Some(result) = cached_font_runs(database, base, family, text, weight, italic) {
        return result;
    }
    if let Some(result) = try_scoped_font_runs(database, base, family, text, (weight, italic)) {
        return result;
    }
    resolve_uncached_font_runs(database, base, family, text, weight, italic)
}

fn try_scoped_font_runs(
    database: &Arc<Database>,
    base: ID,
    family: &str,
    text: &str,
    style: (u16, bool),
) -> Option<Vec<(ID, String)>> {
    let (known, missing) =
        family_scope_cache::lookup_known(database, base, family, style.0, style.1, text)?;
    if missing.is_empty() {
        return rebuild_font_runs(text, &known);
    }
    resolve_partial_font_runs(database, base, family, text, style, known, &missing)
}

fn resolve_partial_font_runs(
    database: &Arc<Database>,
    base: ID,
    family: &str,
    text: &str,
    style: (u16, bool),
    mut selections: HashMap<char, ID>,
    missing: &str,
) -> Option<Vec<(ID, String)>> {
    let (weight, italic) = style;
    let candidates = family_candidates(database, family, weight, italic);
    selection::visit(
        database,
        &candidates,
        missing,
        || html_font_runs(database, base, missing, weight, italic),
        |character, selected| {
            selections.insert(character, selected);
        },
    );
    if !super::font::memo_usable() {
        return None;
    }
    family_scope_cache::store(database, base, family, weight, italic, selections.clone());
    rebuild_font_runs(text, &selections)
}

fn rebuild_font_runs(text: &str, selections: &HashMap<char, ID>) -> Option<Vec<(ID, String)>> {
    let mut result = Vec::new();
    for character in text.chars() {
        append_font_run(&mut result, *selections.get(&character)?, character);
    }
    Some(result)
}

fn resolve_uncached_font_runs(
    database: &Arc<Database>,
    base: ID,
    family: &str,
    text: &str,
    weight: u16,
    italic: bool,
) -> Vec<(ID, String)> {
    let candidates = family_candidates(database, family, weight, italic);
    let mut result = Vec::new();
    let mut selections = HashMap::new();
    selection::visit(
        database,
        &candidates,
        text,
        || html_font_runs(database, base, text, weight, italic),
        |character, selected| {
            if selections.len() < MAX_SELECTED_FONT_MEMO_ENTRIES {
                selections.entry(character).or_insert(selected);
            }
            append_font_run(&mut result, selected, character);
        },
    );
    family_scope_cache::store(database, base, family, weight, italic, selections);
    result
}

fn cached_font_runs(
    database: &Arc<Database>,
    base: ID,
    family: &str,
    text: &str,
    weight: u16,
    italic: bool,
) -> Option<Vec<(ID, String)>> {
    family_scope_cache::lookup_runs(database, base, family, weight, italic, text)
}

#[cfg(test)]
#[path = "svg_rasterize_text_family_runs_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "svg_rasterize_text_family_cache_boundary_tests.rs"]
mod boundary_tests;
