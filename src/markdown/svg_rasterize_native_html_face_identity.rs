use resvg::usvg::fontdb;

const SYSTEM_ROOTS: [&str; 2] = ["/System/Library/", "/Library/Apple/System/Library/"];

pub(super) fn canonical_system_face(face: &fontdb::FaceInfo) -> Option<()> {
    let path = match &face.source {
        fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => path,
        fontdb::Source::Binary(_) => return None,
    };
    let canonical = std::fs::canonicalize(path).ok()?;
    (canonical == *path && SYSTEM_ROOTS.iter().any(|root| path.starts_with(root))).then_some(())
}

pub(super) fn same_source(left: &fontdb::FaceInfo, right: &fontdb::FaceInfo) -> bool {
    left.index == right.index
        && left.post_script_name == right.post_script_name
        && source_path(left) == source_path(right)
}

pub(super) fn source_path(face: &fontdb::FaceInfo) -> Option<&std::path::Path> {
    match &face.source {
        fontdb::Source::File(path) | fontdb::Source::SharedFile(path, _) => Some(path),
        fontdb::Source::Binary(_) => None,
    }
}
