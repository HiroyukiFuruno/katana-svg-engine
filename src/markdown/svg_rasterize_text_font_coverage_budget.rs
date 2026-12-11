const MAX_FONT_COVERAGE_PROBES: u8 = 4;

thread_local! {
    static REMAINING: std::cell::Cell<Option<u8>> = const { std::cell::Cell::new(None) };
}

pub(super) struct Scope(Option<u8>);

impl Scope {
    pub(super) fn enter() -> Self {
        Self(REMAINING.with(|slot| slot.replace(Some(MAX_FONT_COVERAGE_PROBES))))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        REMAINING.with(|slot| slot.set(self.0));
    }
}

pub(in crate::markdown::svg_rasterize::text_shaping) fn take() -> bool {
    REMAINING.with(|slot| {
        let Some(next) = slot.get().and_then(|remaining| remaining.checked_sub(1)) else {
            return false;
        };
        slot.set(Some(next));
        true
    })
}

#[cfg(test)]
mod tests {
    use super::{MAX_FONT_COVERAGE_PROBES, Scope, take};

    #[test]
    fn nested_quota_restores_outer_budget() {
        assert!(!take());
        let _outer = Scope::enter();
        assert!(take());
        let _nested = Scope::enter();
        for _ in 0..MAX_FONT_COVERAGE_PROBES {
            assert!(take());
        }
        assert!(!take());
        drop(_nested);
        assert!(take());
    }
}
