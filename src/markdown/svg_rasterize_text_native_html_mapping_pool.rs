use super::FileStamp;
use fontique::{SourceCache, SourceId, SourceInfo, SourceKind};
use std::os::unix::fs::MetadataExt;
use std::{
    path::{Path, PathBuf},
    sync::{Arc, Mutex, Weak},
};

const MAX_TRACKED_MAPPINGS: usize = 32;
const SYSTEM_FONT_ROOT: &str = "/System/Library/Fonts/";
const MAX_SOURCE_BYTES: u64 = 64 * 1024 * 1024;

pub(in crate::markdown::svg_rasterize) type MappedFontBytes = Arc<dyn AsRef<[u8]> + Send + Sync>;

pub(in crate::markdown::svg_rasterize) fn filesystem_error_to_string<E: std::fmt::Display>(
    error: E,
) -> String {
    error.to_string()
}

struct Mapping {
    path: PathBuf,
    stamp: FileStamp,
    bytes: Weak<dyn AsRef<[u8]> + Send + Sync>,
}

static MAPPINGS: Mutex<Vec<Mapping>> = Mutex::new(Vec::new());

pub(in crate::markdown::svg_rasterize) fn acquire(
    path: &Path,
    stamp: &FileStamp,
    length: u64,
) -> Option<MappedFontBytes> {
    if !stamp.durable_reusable() || !eligible_path(path, length).ok()? {
        return None;
    }
    acquire_verified(path, stamp, length).ok()
}

pub(super) fn acquire_verified(
    path: &Path,
    stamp: &FileStamp,
    length: u64,
) -> Result<MappedFontBytes, String> {
    let mut mappings = MAPPINGS.lock().unwrap_or_else(|error| error.into_inner());
    mappings.retain(|mapping| mapping.bytes.strong_count() != 0);
    if let Some(bytes) = lookup(&mappings, path, stamp) {
        return check_length(bytes, length);
    }
    let bytes = map_immutable_font_data(path, length)?;
    /* WHY: 描画側がマッピングを解放できるよう、プールは最大32件の弱参照だけを保持する。 */
    let excess = (mappings.len() + 1).saturating_sub(MAX_TRACKED_MAPPINGS);
    mappings.drain(..excess);
    mappings.push(Mapping {
        path: path.to_owned(),
        stamp: stamp.clone(),
        bytes: Arc::downgrade(&bytes),
    });
    Ok(bytes)
}

pub(in crate::markdown::svg_rasterize) fn contains(
    path: &Path,
    stamp: &FileStamp,
    bytes: &MappedFontBytes,
) -> bool {
    let mappings = MAPPINGS.lock().unwrap_or_else(|error| error.into_inner());
    lookup(&mappings, path, stamp).is_some_and(|mapped| Arc::ptr_eq(&mapped, bytes))
}

fn lookup(mappings: &[Mapping], path: &Path, stamp: &FileStamp) -> Option<MappedFontBytes> {
    mappings
        .iter()
        .find(|mapping| mapping.path == path && &mapping.stamp == stamp)?
        .bytes
        .upgrade()
}

pub(in crate::markdown::svg_rasterize) fn map_immutable_font_data(
    path: &Path,
    length: u64,
) -> Result<MappedFontBytes, String> {
    let source = SourceInfo::new(SourceId::new(), SourceKind::Path(Arc::from(path)));
    let mut cache = SourceCache::default();
    let blob = cache.get(&source).ok_or("immutable font mapping missing")?;
    check_length(blob.into_raw_parts().0, length)
}

fn check_length(bytes: MappedFontBytes, length: u64) -> Result<MappedFontBytes, String> {
    if bytes.as_ref().as_ref().len() as u64 != length {
        return Err("immutable font mapping length changed".to_owned());
    }
    Ok(bytes)
}

pub(in crate::markdown::svg_rasterize) fn eligible_path(
    path: &Path,
    length: u64,
) -> Result<bool, String> {
    if length > MAX_SOURCE_BYTES || !path.starts_with(SYSTEM_FONT_ROOT) {
        return Ok(false);
    }
    let canonical = path.canonicalize().map_err(filesystem_error_to_string)?;
    if canonical != path {
        return Ok(false);
    }
    let metadata = std::fs::metadata(&canonical).map_err(filesystem_error_to_string)?;
    let root = std::fs::metadata("/").map_err(filesystem_error_to_string)?;
    let mount = nix::sys::statfs::statfs(&canonical).map_err(filesystem_error_to_string)?;
    Ok(eligible_mount(
        mount.filesystem_type_name(),
        mount.flags(),
        metadata.dev() == root.dev(),
    ))
}

pub(in crate::markdown::svg_rasterize) fn eligible_mount(
    filesystem: &str,
    flags: nix::mount::MntFlags,
    same_device: bool,
) -> bool {
    let required = nix::mount::MntFlags::MNT_RDONLY
        .union(nix::mount::MntFlags::MNT_ROOTFS)
        .union(nix::mount::MntFlags::MNT_SNAPSHOT);
    filesystem == "apfs" && flags.contains(required) && same_device
}

#[cfg(test)]
mod tests {
    use super::super::observe_path_stamp;
    use super::{MAPPINGS, acquire_verified};
    use katana_render_support::process::ProcessService;
    use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};

    const CASE: &str = "markdown::svg_rasterize::text_shaping::immutable_font_mappings::tests::poisoned_mapping_pool_recovers_and_rejects_failed_mapping";
    const STAMP_BYTES: &[u8] = b"stamp";

    #[test]
    fn poisoned_mapping_pool_recovers_and_rejects_failed_mapping()
    -> Result<(), Box<dyn std::error::Error>> {
        if !ProcessService::enter_isolated_test_child("KRR_NATIVE_HTML_MAPPING_POOL_CHILD", CASE)? {
            return Ok(());
        }

        let guard = MAPPINGS
            .lock()
            .ok()
            .ok_or("mapping pool was already poisoned")?;
        let interrupted = catch_unwind(AssertUnwindSafe(move || {
            let _guard = guard;
            resume_unwind(Box::new("interrupt mapping pool operation"));
        }));
        assert!(interrupted.is_err());
        assert!(MAPPINGS.is_poisoned());

        let fixture = tempfile::tempdir()?;
        let stamp_source = fixture.path().join("stamp-source.ttf");
        std::fs::write(&stamp_source, STAMP_BYTES)?;
        let stamp = observe_path_stamp(&stamp_source)
            .ok()
            .ok_or("fixture stamp missing")?;
        let missing = fixture.path().join("missing.ttf");
        assert!(acquire_verified(&missing, &stamp, 0).is_err());
        let mapped = acquire_verified(&stamp_source, &stamp, STAMP_BYTES.len() as u64)?;
        assert_eq!(mapped.as_ref().as_ref(), STAMP_BYTES);
        let reused = acquire_verified(&stamp_source, &stamp, STAMP_BYTES.len() as u64)?;
        assert!(std::sync::Arc::ptr_eq(&mapped, &reused));
        assert!(acquire_verified(&stamp_source, &stamp, 0).is_err());
        let weak = std::sync::Arc::downgrade(&mapped);
        drop(reused);
        drop(mapped);
        assert!(weak.upgrade().is_none());
        Ok(())
    }
}
