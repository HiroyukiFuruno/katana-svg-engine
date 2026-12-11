use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, OnceLock},
};

type Lease<V> = Arc<OnceLock<Option<V>>>;

struct NativeEntry<K, V> {
    key: K,
    lease: Lease<V>,
}

pub(super) struct NativeFaceCache<K, V> {
    capacity: usize,
    entries: Mutex<VecDeque<NativeEntry<K, V>>>,
}

impl<K: Eq, V: Clone> NativeFaceCache<K, V> {
    pub(super) const fn new(capacity: usize) -> Self {
        Self {
            capacity,
            entries: Mutex::new(VecDeque::new()),
        }
    }

    pub(super) fn get_with(&self, key: K, create: impl FnOnce() -> Option<V>) -> Option<V> {
        /* WHY: 書体の読込はロック外で行い、同じ物理書体の初期化だけを共有する。 */
        self.lease(key).get_or_init(create).clone()
    }

    fn lease(&self, key: K) -> Lease<V> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(index) = entries.iter().position(|entry| entry.key == key)
            && let Some(entry) = entries.remove(index)
        {
            let lease = Arc::clone(&entry.lease);
            entries.push_back(entry);
            return lease;
        }
        let lease = Arc::new(OnceLock::new());
        if entries.len() == self.capacity
            && let Some(index) = entries
                .iter()
                .position(|entry| Arc::strong_count(&entry.lease) == 1)
        {
            entries.remove(index);
        }
        /* WHY: 全枠が初期化中でも使用中の枠を捨てず、超過分はその要求にだけ返す。 */
        if entries.len() < self.capacity {
            entries.push_back(NativeEntry {
                key,
                lease: Arc::clone(&lease),
            });
        }
        lease
    }
}

#[cfg(test)]
#[path = "svg_rasterize_html_glyph_native_face_cache_tests.rs"]
mod tests;
