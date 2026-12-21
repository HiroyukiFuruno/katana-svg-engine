use super::super::super::diagnostic_binary_fixture::real_database;
use super::super::{MAX_CAPTURED_RECORDS, with_actual_route};
use super::{attempt, record_actual_selected_face};

#[test]
fn discarded_audit_attempt_keeps_preceding_and_accepted_failures() -> Result<(), String> {
    let (database, id, _) = real_database()?;
    let select = || record_actual_selected_face(&database, Some(id));
    let ((), capture) = with_actual_route(|| {
        select();
        let (_, discarded) = attempt(|| {
            select();
            let ((), nested) = attempt(select);
            nested.publish();
        });
        drop(discarded);
        let ((), accepted) = attempt(select);
        accepted.publish();
    });
    assert_eq!(capture.faces.len(), 2);
    assert_eq!(capture.errors.len(), 2);
    assert!(capture.faces.iter().all(|face| face.kind == "Binary"));
    assert_eq!(capture.dropped, 0);
    Ok(())
}

#[test]
fn audit_attempt_restores_parent_on_unwind() -> Result<(), String> {
    let (database, id, _) = real_database()?;
    let ((), capture) = with_actual_route(|| {
        let failed = std::panic::catch_unwind(|| {
            attempt(|| std::panic::resume_unwind(Box::new("parse interrupted")))
        });
        assert!(failed.is_err());
        record_actual_selected_face(&database, Some(id));
    });
    assert_eq!(capture.faces.len(), 1);
    assert_eq!(capture.errors.len(), 1);
    Ok(())
}

#[test]
fn audit_attempt_bounds_pending_faces_and_propagates_overflow() -> Result<(), String> {
    let (database, id, _) = real_database()?;
    let ((), capture) = with_actual_route(|| {
        let ((), outer) = attempt(|| {
            let ((), inner) = attempt(|| {
                for _ in 0..=MAX_CAPTURED_RECORDS {
                    record_actual_selected_face(&database, Some(id));
                }
            });
            assert_eq!(inner.selections.len(), MAX_CAPTURED_RECORDS);
            assert_eq!(inner.dropped, 1);
            inner.publish();
        });
        outer.publish();
    });
    assert_eq!(
        capture.faces.len() + capture.errors.len(),
        MAX_CAPTURED_RECORDS
    );
    assert_eq!(capture.dropped, MAX_CAPTURED_RECORDS + 1);
    Ok(())
}
