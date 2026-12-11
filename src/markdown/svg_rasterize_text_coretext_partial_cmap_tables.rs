use std::fs::File;
use std::os::unix::fs::FileExt;

const MAX_COLLECTION_FACES: usize = 32;
const MAX_SFNT_TABLES: usize = 128;
const MAX_METADATA_BYTES: usize = 98_304;
const SFNT_HEADER_BYTES: usize = 12;
const SFNT_TAG_BYTES: usize = 4;
const SFNT_TABLE_COUNT_START: usize = 4;
const SFNT_TABLE_COUNT_END: usize = 6;
const SFNT_RECORD_BYTES: usize = 16;
const SFNT_RECORD_OFFSET_START: usize = 8;
const SFNT_RECORD_OFFSET_END: usize = 12;
const SFNT_RECORD_LENGTH_END: usize = 16;
const TTC_COUNT_START: usize = 8;
const TTC_OFFSETS_START: u64 = 12;

pub(super) type Span = (u64, usize);

pub(super) fn offsets(file: &File) -> Option<Vec<u64>> {
    let mut header = [0; SFNT_HEADER_BYTES];
    file.read_exact_at(&mut header, 0).ok()?;
    if &header[..SFNT_TAG_BYTES] != b"ttcf" {
        return Some(vec![0]);
    }
    let count =
        u32::from_be_bytes(header[TTC_COUNT_START..SFNT_HEADER_BYTES].try_into().ok()?) as usize;
    if !(1..=MAX_COLLECTION_FACES).contains(&count) {
        return None;
    }
    let mut data = [0; MAX_COLLECTION_FACES * SFNT_TAG_BYTES];
    file.read_exact_at(&mut data[..count * SFNT_TAG_BYTES], TTC_OFFSETS_START)
        .ok()?;
    let (entries, _) = data[..count * SFNT_TAG_BYTES].as_chunks::<SFNT_TAG_BYTES>();
    Some(
        entries
            .iter()
            .map(|entry| u64::from(u32::from_be_bytes(*entry)))
            .collect(),
    )
}

pub(super) fn tables(file: &File, offset: u64, length: u64) -> Option<(Span, Span, bool)> {
    let mut header = [0; SFNT_HEADER_BYTES];
    file.read_exact_at(&mut header, offset).ok()?;
    if !matches!(&header[..SFNT_TAG_BYTES], b"\0\x01\0\0" | b"OTTO" | b"true") {
        return None;
    }
    let count = u16::from_be_bytes(
        header[SFNT_TABLE_COUNT_START..SFNT_TABLE_COUNT_END]
            .try_into()
            .ok()?,
    ) as usize;
    if !(1..=MAX_SFNT_TABLES).contains(&count) {
        return None;
    }
    let mut directory = [0; MAX_SFNT_TABLES * SFNT_RECORD_BYTES];
    file.read_exact_at(
        &mut directory[..count * SFNT_RECORD_BYTES],
        offset.checked_add(SFNT_HEADER_BYTES as u64)?,
    )
    .ok()?;
    table_spans(&directory[..count * SFNT_RECORD_BYTES], length)
}

fn table_spans(directory: &[u8], length: u64) -> Option<(Span, Span, bool)> {
    let (records, remainder) = directory.as_chunks::<SFNT_RECORD_BYTES>();
    if !remainder.is_empty() {
        return None;
    }
    let mut name = None;
    let mut cmap = None;
    let mut variable = false;
    for record in records {
        let output = match &record[..SFNT_TAG_BYTES] {
            b"name" => &mut name,
            b"cmap" => &mut cmap,
            b"fvar" => {
                variable = true;
                continue;
            }
            _ => continue,
        };
        let position = u64::from(be_u32(
            &record[SFNT_RECORD_OFFSET_START..SFNT_RECORD_OFFSET_END],
        )?);
        let size = be_u32(&record[SFNT_RECORD_OFFSET_END..SFNT_RECORD_LENGTH_END])? as usize;
        if size > MAX_METADATA_BYTES
            || position.checked_add(size as u64)? > length
            || output.replace((position, size)).is_some()
        {
            return None;
        }
    }
    Some((name?, cmap?, variable))
}

pub(super) fn read(file: &File, span: Span) -> Option<Vec<u8>> {
    let mut bytes = vec![0; span.1];
    file.read_exact_at(&mut bytes, span.0).ok()?;
    Some(bytes)
}

fn be_u32(raw: &[u8]) -> Option<u32> {
    Some(u32::from_be_bytes(raw.try_into().ok()?))
}
