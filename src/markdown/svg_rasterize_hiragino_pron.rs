pub(super) const HIRAGINO_W3: &str = "/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc";
pub(super) const HIRAGINO_W6: &str = "/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc";

#[cfg(target_os = "macos")]
pub(super) const PRON_PATHS: [&str; 2] = [HIRAGINO_W3, HIRAGINO_W6];
#[cfg(target_os = "macos")]
pub(super) const REGULAR: &str = "HiraKakuProN-W3";
#[cfg(target_os = "macos")]
pub(super) const BOLD: &str = "HiraKakuProN-W6";

#[cfg(target_os = "macos")]
pub(super) fn matches_file(path: &std::path::Path, name: &str) -> bool {
    [REGULAR, BOLD]
        .into_iter()
        .zip(PRON_PATHS)
        .any(|(face, file)| name == face && path == std::path::Path::new(file))
}
