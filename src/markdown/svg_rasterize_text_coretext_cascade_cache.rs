use super::{
    CFRetained, CTFont, CTFontDescriptor, Descriptors, descriptor_path,
    eligible_immutable_system_path,
};
use crate::markdown::svg_rasterize::text_shaping::{FileStamp, stamp_path_uncached};
use std::{cell::RefCell, collections::VecDeque, path::PathBuf, rc::Rc};

const MAX_SELECTIONS: usize = 16;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct SelectionKey(pub(super) u16, pub(super) u64, pub(super) bool);

#[derive(Clone, Default)]
pub(in crate::markdown::svg_rasterize) struct CascadeCache(Rc<RefCell<VecDeque<Selection>>>);

struct Selection {
    key: SelectionKey,
    prefix: Vec<Observed>,
    font: CFRetained<CTFont>,
}

pub(super) struct Observed {
    descriptor: CFRetained<CTFontDescriptor>,
    path: PathBuf,
    stamp: FileStamp,
}

impl Observed {
    pub(super) fn new(descriptor: &CFRetained<CTFontDescriptor>) -> Option<Self> {
        let path = descriptor_path(descriptor)?;
        let stamp = stamp_path_uncached(&path).ok()?;
        (stamp.durable_reusable()
            && eligible_immutable_system_path(&path, stamp.file_length()).ok()?)
        .then(|| Self {
            descriptor: descriptor.clone(),
            path,
            stamp,
        })
    }

    fn unchanged(&self) -> bool {
        stamp_path_uncached(&self.path).ok().as_ref() == Some(&self.stamp)
    }
}

pub(super) fn append(
    prefix: &mut Option<Vec<Observed>>,
    observation: Option<Observed>,
    font: Option<&CTFont>,
) {
    let Some(rows) = prefix.as_mut() else { return };
    if let Some(row) = observation.filter(|row| {
        font.is_none_or(|font| {
            // SAFETY: CoreTextから得た有効な書体の記述子を読む。
            let descriptor = unsafe { font.font_descriptor() };
            descriptor_path(&descriptor).as_ref() == Some(&row.path)
        }) && row.unchanged()
    }) {
        rows.push(row);
    } else {
        *prefix = None;
    }
}

impl CascadeCache {
    pub(super) fn get(&self, list: &Descriptors, key: SelectionKey) -> Option<CFRetained<CTFont>> {
        let entries = self.0.borrow();
        let proof = entries.iter().rev().find(|entry| entry.key == key)?;
        proof
            .prefix
            .iter()
            .enumerate()
            .all(|(index, row)| {
                list.get(index)
                    .and_then(|candidate| candidate.downcast::<CTFontDescriptor>().ok())
                    .as_ref()
                    == Some(&row.descriptor)
                    && row.unchanged()
            })
            .then(|| proof.font.clone())
    }

    pub(super) fn store(&self, key: SelectionKey, prefix: Vec<Observed>, font: CFRetained<CTFont>) {
        let mut entries = self.0.borrow_mut();
        entries.retain(|entry| entry.key != key);
        if entries.len() == MAX_SELECTIONS {
            entries.pop_front();
        }
        entries.push_back(Selection { key, prefix, font });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use objc2_core_foundation::{CFArray, CFString};

    fn font(name: &str) -> CFRetained<CTFont> {
        // SAFETY: 固定テスト書体と有効なサイズを渡す。
        unsafe { CTFont::with_name(&CFString::from_str(name), 16.0, std::ptr::null()) }
    }

    fn descriptors(items: &[&CTFontDescriptor]) -> Descriptors {
        let descriptors = CFArray::from_objects(items);
        // SAFETY: CFArrayの要素は全てCFTypeを継承するCTFontDescriptor。
        unsafe { CFRetained::cast_unchecked(descriptors) }
    }

    #[test]
    fn reuse_requires_the_same_prefix_and_selection_parameters()
    -> Result<(), Box<dyn std::error::Error>> {
        let first = font("Times-Roman");
        let second = font("ArialMT");
        // SAFETY: いずれもCoreTextが作成した有効な書体。
        let (first_descriptor, second_descriptor) =
            unsafe { (first.font_descriptor(), second.font_descriptor()) };
        let key = SelectionKey('装' as u16, 16.0_f64.to_bits(), true);
        let cache = CascadeCache::default();
        cache.store(
            key,
            vec![
                Observed::new(&first_descriptor).ok_or("Times stamp unavailable")?,
                Observed::new(&second_descriptor).ok_or("Arial stamp unavailable")?,
            ],
            second,
        );
        let unchanged = descriptors(&[&first_descriptor, &second_descriptor]);
        assert!(cache.clone().get(&unchanged, key).is_some());
        let reversed = descriptors(&[&second_descriptor, &first_descriptor]);
        assert!(cache.get(&reversed, key).is_none());
        assert!(
            cache
                .get(&unchanged, SelectionKey(key.0, 20.0_f64.to_bits(), key.2))
                .is_none()
        );
        assert!(
            cache
                .get(&unchanged, SelectionKey(key.0, key.1, false))
                .is_none()
        );
        assert!(CascadeCache::default().get(&unchanged, key).is_none());
        Ok(())
    }

    #[test]
    fn changed_physical_file_invalidates_selection() -> Result<(), Box<dyn std::error::Error>> {
        let directory = tempfile::tempdir()?;
        let path = directory.path().join("font.ttf");
        std::fs::write(&path, b"original")?;
        let stamp = stamp_path_uncached(&path).map_err(|()| "initial stat failed")?;
        let font = font("Times-Roman");
        // SAFETY: CoreTextが作成した有効な書体。
        let descriptor = unsafe { font.font_descriptor() };
        let list = descriptors(&[&descriptor]);
        let cache = CascadeCache::default();
        let key = SelectionKey('装' as u16, 16.0_f64.to_bits(), true);
        cache.store(
            key,
            vec![Observed {
                descriptor,
                path: path.clone(),
                stamp,
            }],
            font,
        );
        assert!(cache.get(&list, key).is_some());
        std::fs::write(path, b"replacement has a different length")?;
        assert!(cache.get(&list, key).is_none());
        Ok(())
    }
}
