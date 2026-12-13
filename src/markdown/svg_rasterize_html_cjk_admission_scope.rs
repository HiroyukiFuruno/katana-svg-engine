use super::proof::CreationProof;
use std::{cell::RefCell, sync::Arc};

const MAX_ADMISSIONS_PER_FRAME: usize = 8;

struct Admission {
    proof: Arc<CreationProof>,
    accepted: bool,
}

thread_local! {
    static ADMISSIONS: RefCell<Option<Vec<Admission>>> = const { RefCell::new(None) };
}

pub(in crate::markdown::svg_rasterize) struct CjkAdmissionScope(Option<Vec<Admission>>);

impl CjkAdmissionScope {
    pub(in crate::markdown::svg_rasterize) fn enter() -> Self {
        Self(ADMISSIONS.replace(Some(Vec::new())))
    }
}

impl Drop for CjkAdmissionScope {
    fn drop(&mut self) {
        let _ = ADMISSIONS.replace(self.0.take());
    }
}

pub(super) fn allows(proof: &Arc<CreationProof>, evaluate: impl FnOnce() -> bool) -> bool {
    ADMISSIONS.with_borrow_mut(|active| {
        let Some(admissions) = active.as_mut() else {
            return false;
        };
        if let Some(admission) = admissions
            .iter()
            .find(|item| Arc::ptr_eq(&item.proof, proof))
        {
            return admission.accepted;
        }
        if admissions.len() == MAX_ADMISSIONS_PER_FRAME {
            return false;
        }
        let accepted = evaluate();
        admissions.push(Admission {
            proof: Arc::clone(proof),
            accepted,
        });
        accepted
    })
}

pub(super) fn active() -> bool {
    ADMISSIONS.with_borrow(Option::is_some)
}

#[cfg(test)]
mod tests {
    use super::{CjkAdmissionScope, CreationProof, allows};
    use std::sync::Arc;

    #[test]
    fn admission_is_scoped_to_a_frame_and_a_specific_proof() {
        let original = Arc::new(CreationProof::default());
        let replacement = Arc::new(CreationProof::default());
        assert!(!allows(&original, || panic!("no active frame")));
        {
            let _frame = CjkAdmissionScope::enter();
            assert!(allows(&original, || true));
            assert!(allows(&original, || panic!(
                "same proof is already admitted"
            )));
            assert!(!allows(&replacement, || false));
        }
        let _next_frame = CjkAdmissionScope::enter();
        assert!(!allows(&original, || false));
    }
}
