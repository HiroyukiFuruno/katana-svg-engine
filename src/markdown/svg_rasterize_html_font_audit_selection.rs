use super::{ACTIVE, MAX_CAPTURED_RECORDS, Mode, PASSIVE_AUDIT, error, sources, update};
use resvg::usvg::fontdb::{Database, ID};
use std::cell::Cell;

#[derive(Clone)]
struct Selection {
    face: sources::FaceSource,
    owner: Option<sources::ByteWeak>,
    verified: bool,
}

#[derive(Clone, Default)]
pub(in super::super) struct Batch {
    selections: Vec<Selection>,
    dropped: usize,
}

struct Restore(Option<Batch>);

impl Drop for Restore {
    fn drop(&mut self) {
        replace(self.0.take());
    }
}

fn replace(next: Option<Batch>) -> Option<Batch> {
    ACTIVE.with_borrow_mut(|active| {
        let capture = active.as_mut()?;
        std::mem::replace(&mut capture.pending, next)
    })
}

/* WHY: 検証で読直した解析や棄却した既知書体の試行は、描画に使われた書体に数えない。 */
pub(in super::super) fn attempt<T>(parse: impl FnOnce() -> T) -> (T, Batch) {
    if !PASSIVE_AUDIT.with(Cell::get) {
        return (parse(), Batch::default());
    }
    let restore = Restore(replace(Some(Batch::default())));
    let result = parse();
    let batch = replace(None).unwrap_or_default();
    drop(restore);
    (result, batch)
}

impl Batch {
    pub(in super::super) fn publish(self) {
        if self.dropped > 0 {
            ACTIVE.with_borrow_mut(|active| {
                if let Some(capture) = active {
                    if let Some(parent) = &mut capture.pending {
                        parent.dropped += self.dropped;
                    } else {
                        capture.dropped += self.dropped;
                    }
                }
            });
        }
        for selection in self.selections {
            selection.submit();
        }
    }
}

impl Selection {
    fn submit(self) {
        let direct = ACTIVE.with_borrow_mut(|active| {
            let Some(batch) = active.as_mut().and_then(|capture| capture.pending.as_mut()) else {
                return Some(self);
            };
            if batch.selections.len() < MAX_CAPTURED_RECORDS {
                batch.selections.push(self);
            } else {
                batch.dropped += 1;
            }
            None
        });
        if let Some(selection) = direct {
            selection.record();
        }
    }

    fn record(self) {
        if !self.verified {
            error("selected font source bytes or stable physical stamp could not be audited");
        }
        let cost = if self.owner.is_some() { 2 } else { 1 };
        update(cost, |capture| {
            capture.faces.push(self.face);
            if let Some(owner) = self.owner {
                capture.shared_byte_owners.push(owner);
            }
        });
    }
}

pub(in crate::markdown::svg_rasterize) fn record_actual_selected_face(
    db: &Database,
    id: Option<ID>,
) {
    if !PASSIVE_AUDIT.with(Cell::get) {
        return;
    }
    let Some(face) = id.and_then(|id| db.face(id)) else {
        return;
    };
    /* WHY: 読み直しによる実体の取り違えを防ぐため、採否決定前の選択時点で検査する。 */
    let checked = sources::source_record(face, Mode::Audit);
    let verified = checked.is_some();
    let (face, owner) = checked.unwrap_or_else(|| sources::measured_source_record(face));
    Selection {
        face,
        owner,
        verified,
    }
    .submit();
}

#[cfg(test)]
#[path = "svg_rasterize_html_font_audit_selection_tests.rs"]
mod tests;
