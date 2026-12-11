use super::super::super::font_identity::postscript_name;
use super::{CTFontDescriptor, descriptor_path, eligible_immutable_system_path};
use crate::markdown::svg_rasterize::coretext_descriptor::descriptor_name;
use crate::markdown::svg_rasterize::text_shaping::{FileStamp, stamp_path_uncached};
use rustybuzz::ttf_parser::{cmap, name, name_id};
use std::fs::File;
use std::os::unix::fs::MetadataExt;
use std::path::PathBuf;

#[path = "svg_rasterize_text_coretext_partial_cmap_tables.rs"]
mod tables;
use tables::{Span, offsets, read, tables};

type ProofKey = (PathBuf, FileStamp, String, u16);
type Proof = (ProofKey, Option<bool>);
const MAX_NEGATIVE_CMAP_MEMO_ENTRIES: usize = 64;
const CMAP_FORMAT_END: usize = 2;
const CMAP_COUNT_START: usize = 2;
const CMAP_COUNT_END: usize = 4;
#[cfg(test)]
const TEST_CMAP_HEADER_BYTES: usize = 12;
#[cfg(test)]
const TEST_UNSUPPORTED_FORMAT: u16 = 8;
#[cfg(test)]
const TEST_SUBTABLE_LENGTH: u8 = 6;

thread_local! {
    static PROOFS: std::cell::RefCell<Vec<Proof>> = const { std::cell::RefCell::new(Vec::new()) };
}

pub(super) fn excludes(descriptor: &CTFontDescriptor, unit: u16) -> Option<bool> {
    let path = descriptor_path(descriptor)?;
    let name = descriptor_name(descriptor)?;
    let stamp = stamp_path_uncached(&path).ok()?;
    let key = (path, stamp, name, unit);
    if let Some(known) = PROOFS.with_borrow(|entries| {
        entries
            .iter()
            .find(|(current, _)| *current == key)
            .map(|(_, known)| *known)
    }) {
        return known;
    }
    let proof = validated_coverage(&key);
    PROOFS.with_borrow_mut(|entries| {
        if entries.len() == MAX_NEGATIVE_CMAP_MEMO_ENTRIES {
            entries.remove(0);
        }
        entries.push((key, proof));
    });
    proof
}

fn validated_coverage(key: &ProofKey) -> Option<bool> {
    let (path, stamp, name, unit) = key;
    let info = path.metadata().ok()?;
    if !eligible_immutable_system_path(path, info.len()).ok()? {
        return None;
    }
    let file = File::open(path).ok()?;
    if !same_file_instance(&file, &info) {
        return None;
    }
    let cmap_table = matching_cmap_table(&file, info.len(), name)?;
    let data = read(&file, cmap_table)?;
    let absent = cmap_excludes(&data, *unit)?;
    /* WHY: 読み取り中に書体の実体が変わった結果は候補の除外に使わない。 */
    (stamp_path_uncached(path).ok().as_ref() == Some(stamp)).then_some(absent)
}

fn same_file_instance(file: &File, expected: &std::fs::Metadata) -> bool {
    let Ok(actual) = file.metadata() else {
        return false;
    };
    (actual.dev(), actual.ino(), actual.len()) == (expected.dev(), expected.ino(), expected.len())
}

fn matching_cmap_table(file: &File, length: u64, name: &str) -> Option<Span> {
    let mut chosen = None;
    for offset in offsets(file)? {
        let (name_table, cmap_table, is_variable) = tables(file, offset, length)?;
        let name_bytes = read(file, name_table)?;
        let names = name::Table::parse(&name_bytes)?;
        let mut has_postscript_name = false;
        let mut matched = false;
        for record in names
            .names
            .into_iter()
            .filter(|item| item.name_id == name_id::POST_SCRIPT_NAME)
        {
            has_postscript_name = true;
            matched |= postscript_name(record)? == name;
        }
        if !has_postscript_name {
            return None;
        }
        if !matched {
            continue;
        }
        if is_variable || chosen.replace(cmap_table).is_some() {
            return None;
        }
    }
    chosen
}

fn cmap_excludes(data: &[u8], unit: u16) -> Option<bool> {
    if data.get(..CMAP_FORMAT_END)? != [0, 0] {
        return None;
    }
    let expected = u16::from_be_bytes(
        data.get(CMAP_COUNT_START..CMAP_COUNT_END)?
            .try_into()
            .ok()?,
    ) as usize;
    let table = cmap::Table::parse(data)?;
    if table.subtables.into_iter().count() != expected {
        return None;
    }
    let mut unicode = false;
    for item in table.subtables {
        /* WHY: parserが認識するだけの未対応形式を、字形不在の根拠にしない。 */
        match item.format {
            cmap::Format::MixedCoverage => return None,
            cmap::Format::UnicodeVariationSequences(_) => continue,
            _ => {}
        }
        unicode |= item.is_unicode();
        if item.glyph_index(u32::from(unit)).is_some() {
            return Some(false);
        }
    }
    unicode.then_some(true)
}

#[cfg(test)]
#[path = "svg_rasterize_text_coretext_partial_cmap_tests.rs"]
mod tests;
