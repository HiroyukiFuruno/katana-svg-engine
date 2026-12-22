use super::super::font::{cached_font_has_char_with_generation, memo_usable};
use super::MAX_SELECTED_FONT_MEMO_ENTRIES;
use resvg::usvg::fontdb::{Database, ID};
use std::{collections::HashMap, sync::Arc};

pub(super) fn visit(
    database: &Arc<Database>,
    candidates: &[ID],
    text: &str,
    fallback: impl FnOnce() -> Vec<(ID, String)>,
    mut emit: impl FnMut(char, ID),
) {
    let mut memo = HashMap::new();
    // 指定順ですべての文字を解決できた場合だけ、使用されないOSの代替検索を省く。
    if covered(database, candidates, text, &mut memo) {
        for ch in text.chars() {
            emit(ch, memo[&ch]);
        }
        return;
    }
    for (fallback, run) in fallback() {
        for ch in run.chars() {
            let selected = select_font_face(database, candidates, ch, fallback, &mut memo);
            emit(ch, selected);
        }
    }
}

fn covered(
    database: &Arc<Database>,
    candidates: &[ID],
    text: &str,
    memo: &mut HashMap<char, ID>,
) -> bool {
    if candidates.len() < 2 || text.is_ascii() || !memo_usable() {
        return false;
    }
    for ch in text.chars() {
        if memo.contains_key(&ch) {
            continue;
        }
        if memo.len() == MAX_SELECTED_FONT_MEMO_ENTRIES {
            return false;
        }
        let Some(face) = ordered_font_face(database, candidates, ch) else {
            return false;
        };
        if !memo_usable() {
            return false;
        }
        memo.insert(ch, face);
    }
    true
}

pub(super) fn select_font_face(
    database: &Arc<Database>,
    candidates: &[ID],
    character: char,
    fallback: ID,
    memo: &mut HashMap<char, ID>,
) -> ID {
    if !memo_usable() {
        return ordered_font_face(database, candidates, character).unwrap_or(fallback);
    }
    let selected = memo
        .get(&character)
        .copied()
        .or_else(|| ordered_font_face(database, candidates, character));
    if memo_usable()
        && memo.len() < MAX_SELECTED_FONT_MEMO_ENTRIES
        && let Some(selected) = selected
    {
        memo.insert(character, selected);
    }
    selected.unwrap_or(fallback)
}

pub(super) fn ordered_font_face(
    database: &Arc<Database>,
    candidates: &[ID],
    character: char,
) -> Option<ID> {
    candidates
        .iter()
        .copied()
        .find(|id| cached_font_has_char_with_generation(database, *id, character).0 == Some(true))
}
