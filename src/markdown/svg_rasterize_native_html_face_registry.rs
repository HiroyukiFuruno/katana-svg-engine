use objc2_core_foundation::CFRetained;
use objc2_core_text::CTFont;
use resvg::usvg::{self, fontdb};
use std::{cell::RefCell, sync::Arc};

#[path = "svg_rasterize_native_html_face_identity.rs"]
mod identity;
#[cfg(test)]
use identity::source_path;
use identity::{canonical_system_face, same_source};

#[path = "svg_rasterize_native_html_face_outline_registry.rs"]
mod outlines;
use outlines::OutlineInstances;
pub(super) use outlines::{OutlineInstance, glyph_outline, same_variations};

const ALIAS_PREFIX: &str = "__krr_native_html_face_";
const MAX_FACES: usize = 16;

#[path = "svg_rasterize_native_html_face_baseline.rs"]
mod metrics;
pub(super) use metrics::baseline;

#[path = "svg_rasterize_native_html_face_portable.rs"]
mod portable;
pub(super) use portable::portable_font_family;

pub(in crate::markdown::svg_rasterize) fn is_used_alias(markup: &str, family: &str) -> bool {
    family.starts_with(ALIAS_PREFIX)
        && REGISTRY.with(|registry| {
            registry
                .borrow()
                .as_ref()
                .is_some_and(|faces| faces.iter().any(|entry| entry.alias == family))
        })
        && has_family_attribute(markup, family)
}

struct RegisteredFace {
    alias: String,
    face: fontdb::FaceInfo,
    outlines: OutlineInstances,
    metrics: metrics::FaceMetrics,
    static_font: Option<CFRetained<CTFont>>,
}

thread_local! {
    static REGISTRY: RefCell<Option<Vec<RegisteredFace>>> = const { RefCell::new(None) };
}

pub(in crate::markdown::svg_rasterize) struct Scope {
    previous: Option<Vec<RegisteredFace>>,
}

impl Scope {
    pub(in crate::markdown::svg_rasterize) fn enter() -> Self {
        let previous = REGISTRY.with(|registry| registry.replace(Some(Vec::new())));
        Self { previous }
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        REGISTRY.with(|registry| {
            let _ = registry.replace(self.previous.take());
        });
    }
}

pub(super) fn register(
    face: &fontdb::FaceInfo,
    outline: Option<OutlineInstance>,
) -> Option<String> {
    register_selected(face, outline, None)
}

pub(super) fn register_selected(
    face: &fontdb::FaceInfo,
    outline: Option<OutlineInstance>,
    static_font: Option<CFRetained<CTFont>>,
) -> Option<String> {
    canonical_system_face(face)?;
    REGISTRY.with(|registry| {
        let mut registry = registry.borrow_mut();
        let faces = registry.as_mut()?;
        let entry = registered_face(faces, face)?;
        if let Some(outline) = outline {
            entry.outlines.insert(outline)?;
        }
        if entry.static_font.is_none() {
            entry.static_font = static_font;
        }
        Some(entry.alias.clone())
    })
}

pub(super) fn selected_static_font(face: &fontdb::FaceInfo) -> Option<CFRetained<CTFont>> {
    REGISTRY.with(|registry| {
        let registry = registry.borrow();
        let entry = registry
            .as_ref()?
            .iter()
            .find(|entry| same_source(&entry.face, face))?;
        entry.static_font.clone()
    })
}

fn registered_face<'a>(
    faces: &'a mut Vec<RegisteredFace>,
    face: &fontdb::FaceInfo,
) -> Option<&'a mut RegisteredFace> {
    if let Some(index) = faces
        .iter()
        .position(|entry| same_source(&entry.face, face))
    {
        return faces.get_mut(index);
    }
    if faces.len() >= MAX_FACES {
        return None;
    }
    let alias = format!("{ALIAS_PREFIX}{}", faces.len());
    faces.push(RegisteredFace {
        alias,
        face: face.clone(),
        outlines: OutlineInstances::default(),
        metrics: metrics::FaceMetrics::default(),
        static_font: None,
    });
    faces.last_mut()
}

pub(in crate::markdown::svg_rasterize) fn apply(
    markup: &str,
    database: &Arc<fontdb::Database>,
) -> Arc<fontdb::Database> {
    let used = REGISTRY.with(|registry| {
        let registry = registry.borrow();
        registry
            .as_deref()
            .unwrap_or(&[])
            .iter()
            .filter(|entry| has_family_attribute(markup, &entry.alias))
            .map(aliased_face)
            .collect::<Vec<_>>()
    });
    if used.is_empty() {
        return Arc::clone(database);
    }
    let mut cloned = database.as_ref().clone();
    for face in used {
        cloned.push_face_info(face);
    }
    Arc::new(cloned)
}

fn has_family_attribute(markup: &str, family: &str) -> bool {
    markup.contains(&format!("font-family=\"&quot;{family}&quot;\""))
}

fn aliased_face(entry: &RegisteredFace) -> fontdb::FaceInfo {
    let mut face = entry.face.clone();
    face.id = fontdb::ID::dummy();
    face.families = vec![(entry.alias.clone(), fontdb::Language::English_UnitedStates)];
    face
}

pub(in crate::markdown::svg_rasterize) fn select_alias(
    font: &usvg::Font,
    database: &fontdb::Database,
) -> Option<Option<fontdb::ID>> {
    for family in font.families() {
        let usvg::FontFamily::Named(name) = family else {
            continue;
        };
        if !name.starts_with(ALIAS_PREFIX) {
            continue;
        }
        let mut matches = database
            .faces()
            .filter(|face| face.families.iter().any(|(family, _)| family == name))
            .map(|face| face.id);
        let first = matches.next();
        return Some(first.filter(|_| matches.next().is_none()));
    }
    None
}

#[cfg(test)]
#[path = "svg_rasterize_native_html_face_registry_tests.rs"]
mod tests;
