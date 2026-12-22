use super::{
    family_scope_cache, resolve_partial_font_runs, select_font_face, try_scoped_font_runs,
};
use resvg::usvg::fontdb::{Database, ID, Source};
use std::{collections::HashMap, sync::Arc};

const WEIGHT: u16 = 400;
const FAMILY: &str = "Noto Sans";

fn real_font_database() -> Result<(Arc<Database>, ID), String> {
    let mut database = Database::new();
    database.load_font_data(include_bytes!("../../assets/fonts/NotoSans-Regular.ttf").to_vec());
    let base = database
        .faces()
        .next()
        .ok_or("bundled font did not load")?
        .id;
    Ok((Arc::new(database), base))
}

#[test]
fn complete_scoped_selection_reconstructs_actual_text() -> Result<(), String> {
    let (database, base) = real_font_database()?;
    super::super::font::with_validated_stamp_batch(|| {
        let _scope = family_scope_cache::Scope::enter();
        family_scope_cache::store(
            &database,
            base,
            FAMILY,
            WEIGHT,
            false,
            [('A', base), ('V', base)],
        );
        assert_eq!(
            try_scoped_font_runs(&database, base, FAMILY, "AVA", (WEIGHT, false)),
            Some(vec![(base, "AVA".to_owned())])
        );
    });
    Ok(())
}

#[test]
fn disabled_memo_selects_real_face_without_retaining_a_character() -> Result<(), String> {
    let (database, base) = real_font_database()?;
    assert!(!super::super::font::memo_usable());
    let mut memo = HashMap::new();
    assert_eq!(
        select_font_face(&database, &[base], 'A', ID::dummy(), &mut memo),
        base
    );
    assert!(memo.is_empty());
    Ok(())
}

#[test]
fn partial_selection_without_stamp_scope_is_not_committed() -> Result<(), String> {
    let (database, base) = real_font_database()?;
    assert!(!super::super::font::memo_usable());
    let _scope = family_scope_cache::Scope::enter();
    let known = HashMap::from([('A', base)]);
    assert!(
        resolve_partial_font_runs(&database, base, FAMILY, "AB", (WEIGHT, false), known, "B")
            .is_none()
    );
    assert!(
        family_scope_cache::lookup_runs(&database, base, FAMILY, WEIGHT, false, "AB").is_none()
    );
    Ok(())
}

#[test]
fn covered_characters_do_not_start_system_fallback() -> Result<(), String> {
    let (database, base) = real_font_database()?;
    super::super::font::with_validated_stamp_batch(|| {
        let mut result = Vec::new();
        let mut searched = false;
        super::selection::visit(
            &database,
            &[base, base],
            "AéA",
            || {
                searched = true;
                super::html_font_runs(&database, base, "AéA", WEIGHT, false)
            },
            |ch, id| result.push((ch, id)),
        );
        assert_eq!(result, [('A', base), ('é', base), ('A', base)]);
        assert!(!searched);
    });
    Ok(())
}

#[test]
fn missing_first_candidate_invalidates_covered_selection() -> Result<(), String> {
    let (mut database, base) = real_font_database()?;
    let directory = tempfile::tempdir().map_err(|error| error.to_string())?;
    let path = directory.path().join("removed.ttf");
    std::fs::write(
        &path,
        include_bytes!("../../assets/fonts/NotoSans-Regular.ttf"),
    )
    .map_err(|error| error.to_string())?;
    let file_faces = Arc::get_mut(&mut database)
        .ok_or("expected an unshared font database")?
        .load_font_source(Source::File(path.clone()));
    let removed = *file_faces.first().ok_or("test file font did not load")?;
    std::fs::remove_file(path).map_err(|error| error.to_string())?;

    let mut attempts = Vec::new();
    super::super::font::with_validated_stamp_batch(|| {
        let started_cached = super::super::font::memo_usable();
        let mut result = Vec::new();
        let mut searched = false;
        super::selection::visit(
            &database,
            &[removed, base],
            "é",
            || {
                searched = true;
                vec![(ID::dummy(), "é".to_owned())]
            },
            |ch, id| result.push((ch, id)),
        );
        assert_eq!(result, [('é', base)]);
        assert!(!super::super::font::memo_usable());
        attempts.push((started_cached, searched));
    });
    assert_eq!(attempts, [(true, true), (false, true)]);
    Ok(())
}

#[test]
fn uncovered_characters_use_original_fallback_once_and_keep_order() -> Result<(), String> {
    let (database, base) = real_font_database()?;
    super::super::font::with_validated_stamp_batch(|| {
        let text = "é日é";
        let mut searched = false;
        let mut result = Vec::new();
        super::selection::visit(
            &database,
            &[base, base],
            text,
            || {
                searched = true;
                vec![(ID::dummy(), text.to_owned())]
            },
            |ch, id| result.push((ch, id)),
        );
        assert!(searched);
        assert_eq!(result, [('é', base), ('日', ID::dummy()), ('é', base)]);
    });
    Ok(())
}
