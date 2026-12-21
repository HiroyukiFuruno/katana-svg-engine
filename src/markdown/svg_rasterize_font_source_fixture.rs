#[cfg(target_os = "macos")]
pub(super) fn mapped_source(path: &std::path::Path) -> Result<resvg::usvg::fontdb::Source, String> {
    let info = fontique::SourceInfo::new(
        fontique::SourceId::new(),
        fontique::SourceKind::Path(std::sync::Arc::from(path)),
    );
    let data = fontique::SourceCache::default()
        .get(&info)
        .ok_or("library map failed")?
        .into_raw_parts()
        .0;
    Ok(resvg::usvg::fontdb::Source::SharedFile(
        path.to_path_buf(),
        data,
    ))
}
