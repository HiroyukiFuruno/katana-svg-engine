use super::{TEST_CMAP_HEADER_BYTES, TEST_SUBTABLE_LENGTH, TEST_UNSUPPORTED_FORMAT, cmap_excludes};

const TEST_PLATFORM_ID: u8 = 3;
const TEST_SUBTABLE_END: usize = 18;
const TEST_FORMAT_END: usize = 14;

fn supported_cmap() -> Vec<u8> {
    let mut cmap = vec![0; TEST_CMAP_HEADER_BYTES + 262];
    cmap[..TEST_CMAP_HEADER_BYTES].copy_from_slice(&[
        0,
        0,
        0,
        1,
        0,
        0,
        0,
        TEST_PLATFORM_ID,
        0,
        0,
        0,
        TEST_CMAP_HEADER_BYTES as u8,
    ]);
    cmap[TEST_CMAP_HEADER_BYTES..TEST_SUBTABLE_END].copy_from_slice(&[
        0,
        0,
        1,
        TEST_SUBTABLE_LENGTH,
        0,
        0,
    ]);
    cmap[TEST_SUBTABLE_END + usize::from(b'A')] = 1;
    cmap
}

#[test]
fn excludes_only_a_missing_scalar_in_a_supported_unicode_table() {
    let cmap = supported_cmap();
    assert_eq!(cmap_excludes(&cmap, u16::from(b'A')), Some(false));
    assert_eq!(cmap_excludes(&cmap, u16::from(b'B')), Some(true));
    assert_eq!(
        cmap_excludes(&cmap[..TEST_SUBTABLE_END], u16::from(b'B')),
        None
    );
    assert_unsupported_subtable_is_unproven(cmap);
}

fn assert_unsupported_subtable_is_unproven(mut cmap: Vec<u8>) {
    /* WHY: 解釈されないサブテーブルがあると、不在の根拠にできない。 */
    cmap[TEST_CMAP_HEADER_BYTES..TEST_FORMAT_END]
        .copy_from_slice(&TEST_UNSUPPORTED_FORMAT.to_be_bytes());
    assert_eq!(cmap_excludes(&cmap, u16::from(b'B')), None);
}
