use super::NativeFaceCache;
use std::{
    sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering},
    },
    thread,
};

#[test]
fn native_face_cache_caches_some() {
    let cache = NativeFaceCache::new(1);
    let created = AtomicUsize::new(0);

    assert_eq!(
        cache.get_with(1_u8, || {
            created.fetch_add(1, Ordering::Relaxed);
            Some("one")
        }),
        Some("one")
    );
    assert_eq!(
        cache.get_with(1_u8, || {
            created.fetch_add(1, Ordering::Relaxed);
            Some("recreated")
        }),
        Some("one")
    );

    assert_eq!(created.load(Ordering::Relaxed), 1);
}

#[test]
fn native_face_cache_caches_none() {
    let cache = NativeFaceCache::new(1);
    let created = AtomicUsize::new(0);
    assert_eq!(
        cache.get_with(2_u8, || {
            created.fetch_add(1, Ordering::Relaxed);
            None::<&str>
        }),
        None
    );
    assert_eq!(
        cache.get_with(2_u8, || {
            created.fetch_add(1, Ordering::Relaxed);
            Some("recreated-none")
        }),
        None
    );
    assert_eq!(created.load(Ordering::Relaxed), 1);
}

#[test]
fn native_face_cache_updates_lru_access_order() {
    let cache = NativeFaceCache::new(2);
    let recreated = AtomicUsize::new(0);

    assert_eq!(cache.get_with("a", || Some(1)), Some(1));
    assert_eq!(cache.get_with("b", || Some(2)), Some(2));
    assert_eq!(cache.get_with("a", || Some(10)), Some(1));
    assert_eq!(cache.get_with("c", || Some(3)), Some(3));

    assert_eq!(cache.get_with("a", || Some(10)), Some(1));
    assert_eq!(
        cache.get_with("b", || {
            recreated.fetch_add(1, Ordering::Relaxed);
            Some(20)
        }),
        Some(20)
    );
    assert_eq!(recreated.load(Ordering::Relaxed), 1);
}

#[test]
fn native_face_cache_initializes_a_key_once_under_concurrent_gets() -> Result<(), String> {
    const THREADS: usize = 8;
    let cache = Arc::new(NativeFaceCache::new(2));
    let start = Arc::new(Barrier::new(THREADS));
    let created = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::with_capacity(THREADS);

    for _ in 0..THREADS {
        let cache = Arc::clone(&cache);
        let start = Arc::clone(&start);
        let created = Arc::clone(&created);
        handles.push(thread::spawn(move || {
            start.wait();
            cache.get_with(7_u8, || {
                created.fetch_add(1, Ordering::SeqCst);
                Some(42_u32)
            })
        }));
    }

    for handle in handles {
        assert_eq!(
            handle.join().map_err(|_| "cache worker panicked")?,
            Some(42)
        );
    }
    assert_eq!(created.load(Ordering::SeqCst), 1);
    Ok(())
}

#[test]
fn native_face_cache_does_not_evict_a_lease_in_use() {
    let cache = NativeFaceCache::new(1);
    let lease = cache.lease("busy");
    assert_eq!(cache.get_with("overflow", || Some(1)), Some(1));
    assert_eq!(cache.get_with("overflow", || Some(2)), Some(2));

    assert_eq!(cache.get_with("busy", || Some(3)), Some(3));
    assert_eq!(lease.get(), Some(&Some(3)));
}
