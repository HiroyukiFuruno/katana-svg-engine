use super::fallback::test_support::{
    B_CMAP_LENGTH, SFNT_CHECKSUM_WORD_BYTES, b_cmap, sfnt_checksum,
};

const SFNT_TABLE_CHECKSUM_OFFSET: usize = 4;
const SFNT_TABLE_LENGTH_OFFSET: usize = 12;
const HEAD_CHECKSUM_ADJUSTMENT_OFFSET: usize = 8;
const SFNT_CHECKSUM_MAGIC: u32 = 0xB1B0_AFBA;
type CmapDirectory = Result<(usize, usize, usize), String>;

pub(super) fn assert_cmap_rewrite_rejects_an_invalid_sfnt_signature(
    cmap_directory: fn(&[u8]) -> CmapDirectory,
) {
    let mut font = crate::markdown::svg_rasterize::font_file_fixture::FONT_BYTES.to_vec();
    font[..4].copy_from_slice(b"bad!");
    assert_eq!(
        font_with_only_b_cmap(&font, cmap_directory)
            .err()
            .as_deref(),
        Some("font invalid")
    );
}

pub(super) fn font_with_only_b_cmap(
    font: &[u8],
    cmap_directory: impl FnOnce(&[u8]) -> CmapDirectory,
) -> Result<Vec<u8>, String> {
    let (record, offset, head) = cmap_directory(font)?;
    let glyph = rustybuzz::ttf_parser::Face::parse(font, 0)
        .map_err(|_| "font invalid")?
        .glyph_index('B')
        .ok_or("B glyph missing")?
        .0;
    let mut changed = font.to_vec();
    rewrite_cmap(&mut changed, record, offset, head, glyph);
    Ok(changed)
}

fn rewrite_cmap(changed: &mut [u8], record: usize, offset: usize, head: usize, glyph: u16) {
    let cmap = b_cmap(glyph);
    changed[offset..offset + cmap.len()].copy_from_slice(&cmap);
    changed[record + SFNT_TABLE_CHECKSUM_OFFSET
        ..record + SFNT_TABLE_CHECKSUM_OFFSET + SFNT_CHECKSUM_WORD_BYTES]
        .copy_from_slice(&sfnt_checksum(&cmap).to_be_bytes());
    let cmap_len = B_CMAP_LENGTH.to_be_bytes();
    changed[record + SFNT_TABLE_LENGTH_OFFSET
        ..record + SFNT_TABLE_LENGTH_OFFSET + SFNT_CHECKSUM_WORD_BYTES]
        .copy_from_slice(&cmap_len);
    changed[head + HEAD_CHECKSUM_ADJUSTMENT_OFFSET
        ..head + HEAD_CHECKSUM_ADJUSTMENT_OFFSET + SFNT_CHECKSUM_WORD_BYTES]
        .fill(0);
    let adjustment = SFNT_CHECKSUM_MAGIC.wrapping_sub(sfnt_checksum(changed));
    changed[head + HEAD_CHECKSUM_ADJUSTMENT_OFFSET
        ..head + HEAD_CHECKSUM_ADJUSTMENT_OFFSET + SFNT_CHECKSUM_WORD_BYTES]
        .copy_from_slice(&adjustment.to_be_bytes());
}

pub(super) fn rewrite_with_same_modified_time(
    path: &std::path::Path,
    bytes: &[u8],
) -> std::io::Result<()> {
    let modified = std::fs::metadata(path)?.modified()?;
    std::fs::write(path, bytes)?;
    std::fs::OpenOptions::new()
        .write(true)
        .open(path)?
        .set_times(std::fs::FileTimes::new().set_modified(modified))
}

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
