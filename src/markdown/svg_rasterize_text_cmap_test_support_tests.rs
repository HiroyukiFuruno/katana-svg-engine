use super::{font_with_only_b_cmap, rewrite_with_same_modified_time};

#[test]
fn cmap_rewrite_rejects_font_bytes_that_do_not_decode_after_directory_lookup() {
    assert_eq!(
        font_with_only_b_cmap(b"invalid font", |_| Ok((0, 0, 0))),
        Err("font invalid".to_owned())
    );
}

#[test]
fn cmap_rewrite_rejects_a_font_without_the_requested_latin_glyph() {
    let japanese_font =
        include_bytes!("../../tests/fixtures/fonts/han-kerning/NotoSansCJKjp-han14.otf");
    assert_eq!(
        font_with_only_b_cmap(japanese_font, |_| Ok((0, 0, 0))),
        Err("B glyph missing".to_owned())
    );
}

#[test]
fn cmap_fixture_rewrite_cannot_replace_a_directory_with_font_bytes() -> std::io::Result<()> {
    let directory = tempfile::tempdir()?;
    assert!(rewrite_with_same_modified_time(directory.path(), b"font").is_err());
    assert!(directory.path().is_dir());
    Ok(())
}

#[test]
fn cmap_fixture_rewrite_does_not_create_a_missing_file() -> std::io::Result<()> {
    let directory = tempfile::tempdir()?;
    let path = directory.path().join("missing.ttf");
    assert_eq!(
        rewrite_with_same_modified_time(&path, b"font")
            .err()
            .map(|error| error.kind()),
        Some(std::io::ErrorKind::NotFound)
    );
    assert!(!path.exists());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn cmap_fixture_rewrite_reports_a_write_failure() {
    let result = rewrite_with_same_modified_time(std::path::Path::new("/dev/full"), b"font");
    assert_eq!(
        result.err().and_then(|error| error.raw_os_error()),
        Some(nix::libc::ENOSPC)
    );
}
