use super::{ALIAS_PREFIX, REGISTRY, RegisteredFace};
use crate::markdown::svg_rasterize::font::platform::BaselineMetrics;
use crate::markdown::svg_rasterize::measurement_diagnostic::{baseline_finish, baseline_start};
use resvg::usvg::fontdb::{Database, ID};
use std::{cell::Cell, ops::ControlFlow};

pub(super) type FaceMetrics = Cell<Option<BaselineMetrics>>;

pub(in crate::markdown::svg_rasterize) fn baseline(
    family: &str,
    size: f32,
    height: f32,
) -> ControlFlow<Option<f32>> {
    if !family.starts_with(ALIAS_PREFIX) {
        return ControlFlow::Continue(());
    }
    let started = baseline_start();
    let mut hit = false;
    let result = REGISTRY.with(|registry| {
        let registry = registry.borrow();
        let entry = registry
            .as_ref()?
            .iter()
            .find(|entry| entry.alias == family)?;
        let name = &entry.face.families.first()?.0;
        hit = entry.metrics.get().is_some();
        Some(registered_metrics(entry)?.baseline(name, size, height))
    });
    baseline_finish(hit, started);
    ControlFlow::Break(result)
}

fn registered_metrics(entry: &RegisteredFace) -> Option<BaselineMetrics> {
    if let Some(metrics) = entry.metrics.get() {
        return Some(metrics);
    }
    // 書体名で選び直すと代替表示に使ったウェイトやコレクション内の位置が失われる。
    let mut face = entry.face.clone();
    face.id = ID::dummy();
    let mut database = Database::new();
    let id = database.push_face_info(face);
    let metrics = BaselineMetrics::read(&database, id)?;
    entry.metrics.set(Some(metrics));
    Some(metrics)
}
