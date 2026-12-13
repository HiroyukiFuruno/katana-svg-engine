use resvg::usvg;
use std::{collections::BTreeSet, path::Path};

#[cfg(target_os = "macos")]
use super::super::shared_raster::shared_sources::SharedSourceSeed;

#[cfg(target_os = "macos")]
thread_local! {
    static SEEDS: std::cell::RefCell<Vec<SharedSourceSeed>> = const { std::cell::RefCell::new(Vec::new()) };
}

#[cfg(target_os = "macos")]
pub(in super::super) fn with_seeded<T>(
    seeds: Vec<SharedSourceSeed>,
    operation: impl FnOnce() -> T,
) -> T {
    struct Restore(Vec<SharedSourceSeed>);
    impl Drop for Restore {
        fn drop(&mut self) {
            let _ = SEEDS.with(|slot| slot.replace(std::mem::take(&mut self.0)));
        }
    }
    let _restore = Restore(SEEDS.with(|slot| slot.replace(seeds)));
    operation()
}

pub(in super::super) fn load_font_file(database: &mut usvg::fontdb::Database, path: &Path) {
    #[cfg(target_os = "macos")]
    if let Some(data) = SEEDS.with(|seeds| {
        use crate::markdown::svg_rasterize::text_shaping::stamp_path_uncached;
        let seeds = seeds.borrow();
        let (_, stamp, data) = seeds.iter().find(|(expected, _, _)| expected == path)?;
        if stamp_path_uncached(path).as_ref() != Ok(stamp) {
            return None;
        }
        Some(std::sync::Arc::clone(data))
    }) {
        database.load_font_source(usvg::fontdb::Source::SharedFile(path.to_path_buf(), data));
        return;
    }
    database.load_font_source(usvg::fontdb::Source::File(path.to_path_buf()));
}

#[cfg(test)]
pub(in super::super) fn load_font_paths(
    database: &mut usvg::fontdb::Database,
    paths: &[&str],
) -> usize {
    let mut loaded_paths = BTreeSet::new();
    load_font_paths_once(database, paths, &mut loaded_paths)
}

pub(in super::super) fn canonical_font_source_path(
    path: &Path,
) -> std::io::Result<std::path::PathBuf> {
    std::fs::canonicalize(path)
}

pub(in super::super) fn load_font_paths_once(
    database: &mut usvg::fontdb::Database,
    paths: &[&str],
    loaded_paths: &mut BTreeSet<std::path::PathBuf>,
) -> usize {
    let mut loaded = 0;
    for path in paths {
        let path = Path::new(path);
        let should_load = match canonical_font_source_path(path) {
            Ok(identity) => loaded_paths.insert(identity),
            Err(_) => true,
        };
        if path.is_file() && should_load {
            load_font_file(database, path);
            loaded += 1;
        }
    }
    loaded
}
