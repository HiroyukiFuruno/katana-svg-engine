use super::{legacy_options, selected_face, text_shaping};
use resvg::usvg;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

pub(super) fn known_tree(
    svg: &str,
    options: &usvg::Options<'_>,
    valid: &AtomicBool,
    selected: &AtomicBool,
    context: Option<&Arc<selected_face::Context>>,
    #[cfg(any(test, feature = "test-support"))]
    timing: &super::super::raster_observer::TreeParseTiming,
) -> Result<usvg::Tree, usvg::Error> {
    validated_parse(
        || {
            reset_known_attempt(valid, selected);
            let legacy = context
                .filter(|_| !text_shaping::known_memo_usable())
                .and_then(|context| legacy_options(context));
            let attempt = begin_selected_attempt(context, legacy.is_none());
            let active_options = legacy.as_ref().map_or(options, |options| &options.0);
            #[cfg(any(test, feature = "test-support"))]
            let result = timing.tree(svg, active_options);
            #[cfg(not(any(test, feature = "test-support")))]
            let result = usvg::Tree::from_str(svg, active_options);
            if legacy.is_none() {
                finish_selected_attempt(context, attempt.as_ref(), &result, valid);
            }
            if let Some((_, legacy_valid, legacy_selected)) = &legacy {
                valid.store(legacy_valid.load(Ordering::Relaxed), Ordering::Relaxed);
                selected.store(legacy_selected.load(Ordering::Relaxed), Ordering::Relaxed);
            }
            drop(attempt);
            result
        },
        || adoptable(valid, selected),
    )
}

fn finish_selected_attempt(
    context: Option<&Arc<selected_face::Context>>,
    attempt: Option<&selected_face::Attempt<'_>>,
    result: &Result<usvg::Tree, usvg::Error>,
    valid: &AtomicBool,
) {
    if let Some(context) = context
        && (attempt.is_none()
            || result
                .as_ref()
                .is_ok_and(|tree| !context.finish(tree.fontdb())))
    {
        valid.store(false, Ordering::Relaxed);
    }
}

fn reset_known_attempt(valid: &AtomicBool, selected: &AtomicBool) {
    valid.store(true, Ordering::Relaxed);
    selected.store(false, Ordering::Relaxed);
    #[cfg(any(test, feature = "test-support"))]
    super::super::raster_observer::known_attempt();
}

fn begin_selected_attempt<'a>(
    context: Option<&'a Arc<selected_face::Context>>,
    selected_route: bool,
) -> Option<selected_face::Attempt<'a>> {
    if selected_route {
        context.and_then(|context| context.begin())
    } else {
        None
    }
}

pub(super) fn adoptable(valid: &AtomicBool, selected: &AtomicBool) -> bool {
    valid.load(Ordering::Relaxed) && selected.load(Ordering::Relaxed)
}

pub(super) fn validated_parse(
    mut parse: impl FnMut() -> Result<usvg::Tree, usvg::Error>,
    adopted: impl FnOnce() -> bool,
) -> Result<usvg::Tree, usvg::Error> {
    #[cfg(any(test, feature = "test-support"))]
    {
        let (result, selections) = text_shaping::with_validated_tree_parse(|| {
            super::super::lazy_diagnostic::attempt(&mut parse)
        });
        if result.is_ok() && adopted() {
            selections.publish();
        }
        result
    }
    #[cfg(not(any(test, feature = "test-support")))]
    {
        let _ = adopted;
        text_shaping::with_validated_tree_parse(&mut parse)
    }
}
