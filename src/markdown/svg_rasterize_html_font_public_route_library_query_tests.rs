use super::super::{HtmlFontRequest, admission, sources};
use crate::markdown::svg_rasterize::SvgRasterizeOps;
use resvg::usvg::fontdb::{Database, FaceInfo, Family, Query, Source};
use std::sync::Arc;

fn face_identity(face: &FaceInfo) -> serde_json::Value {
    let (kind, path) = match &face.source {
        Source::Binary(_) => ("Binary", None),
        Source::File(path) => ("File", Some(path.display().to_string())),
        Source::SharedFile(path, _) => ("SharedFile", Some(path.display().to_string())),
    };
    serde_json::json!({
        "sourceKind": kind, "sourcePath": path, "faceIndex": face.index,
        "families": face.families.iter().map(|(name, _)| name).collect::<Vec<_>>(),
        "postScriptName": face.post_script_name, "weight": face.weight.0,
        "style": format!("{:?}", face.style), "stretch": format!("{:?}", face.stretch),
    })
}

#[test]
fn public_fixture_generic_query_matches_accepted_admission() -> Result<(), String> {
    let request = HtmlFontRequest::from_text("sans-serif", "Open linked page");
    let (known, proof) = sources::build_known_html_font_db(&request);
    let known = Arc::new(known);
    let eager = sources::build_html_font_db(&request);
    let query = Query {
        families: &[Family::SansSerif],
        ..Query::default()
    };
    let known_id = known
        .query(&query)
        .ok_or("known generic query face missing")?;
    let eager_id = eager
        .query(&query)
        .ok_or("eager generic query face missing")?;
    let known_face = face_identity(known.face(known_id).ok_or("known query face missing")?);
    let eager_face = face_identity(eager.face(eager_id).ok_or("eager query face missing")?);
    assert_eq!(known_face, eager_face);
    let admitted = SvgRasterizeOps::with_html_font_render_scope(|| {
        admission::admit(&known, &proof, "sans-serif", "Open linked page", 400, false)
    });
    if let Some(id) = admitted {
        assert_eq!(id, known_id, "accepted admission must match library query");
    }
    record_generic_query(&known, known_face, eager_face, admitted.is_some());
    Ok(())
}

fn record_generic_query(
    known: &Database,
    known_face: serde_json::Value,
    eager_face: serde_json::Value,
    admitted: bool,
) {
    println!(
        "KRR_PUBLIC_FIXTURE_GENERIC_LIBRARY_QUERY {}",
        serde_json::json!({
            "knownFace": known_face, "eagerFace": eager_face,
            "genericFamily": known.family_name(&Family::SansSerif),
            "admitted": admitted, "rasterRouteObserved": false,
            "timingAcceptance": false,
        })
    );
}
