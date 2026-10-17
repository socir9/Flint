use super::*;
use std::{
    rc::Rc,
    sync::atomic::AtomicUsize,
    time::{Duration, Instant},
};
#[test]
fn stage_c_weighted_lru_and_real_reference_release() {
    let mut cache = Cache::new(20);
    let pixels = Rc::new(vec![0u8; 12]);
    let weak = Rc::downgrade(&pixels);
    cache.insert("a".into(), pixels.clone(), 12);
    let mut ui = Some(pixels); // model clone also owns the decoded allocation
    cache.insert("b".into(), Rc::new(vec![0; 9]), 9);
    assert!(!cache.contains(&"a".into()));
    assert!(weak.upgrade().is_some());
    ui.take();
    assert!(weak.upgrade().is_none());
    cache.insert("c".into(), Rc::new(vec![0; 8]), 8);
    cache.get(&"b".into());
    cache.insert("d".into(), Rc::new(vec![0; 8]), 8);
    assert!(!cache.contains(&"c".into()));
    assert!(cache.bytes() <= 20);
    assert!(!cache.insert("oversize".into(), Rc::new(vec![]), 21));
}
#[test]
fn stage_c_100_500_images_and_long_sessions_stay_in_byte_budget() {
    for budget in [DESKTOP_BYTES, ANDROID_BYTES] {
        let mut cache = Cache::new(budget);
        for count in [0, 100, 500, 5000] {
            for index in 0..count {
                // charges original RGBA costs, without allocating 8GiB
                cache.insert(PathBuf::from(index.to_string()), (), 2048 * 2048 * 4);
                assert!(cache.bytes() <= budget);
            }
            eprintln!(
                "logical originals={count} budget={budget} retained={}",
                cache.bytes()
            );
            cache.clear();
            assert_eq!(cache.bytes(), 0);
        }
        for index in 0..5000 {
            cache.insert(PathBuf::from(index.to_string()), (), 4);
        }
        assert!(cache.entries.len() <= MAX_ENTRIES);
        assert!(cache.bytes() <= budget);
    }
}
static ACTIVE: AtomicUsize = AtomicUsize::new(0);
static MAX_ACTIVE: AtomicUsize = AtomicUsize::new(0);
static CALLS: AtomicUsize = AtomicUsize::new(0);
fn controlled(path: &std::path::Path, cancel: &AtomicBool) -> Result<Frame, String> {
    let active = ACTIVE.fetch_add(1, Ordering::SeqCst) + 1;
    MAX_ACTIVE.fetch_max(active, Ordering::SeqCst);
    CALLS.fetch_add(1, Ordering::SeqCst);
    let start = Instant::now();
    while path == std::path::Path::new("blocked")
        && !cancel.load(Ordering::Acquire)
        && start.elapsed() < Duration::from_secs(2)
    {
        std::thread::sleep(Duration::from_millis(2));
    }
    ACTIVE.fetch_sub(1, Ordering::SeqCst);
    if cancel.load(Ordering::Acquire) {
        Err("cancelled".into())
    } else {
        Ok(Frame {
            width: 1,
            height: 1,
            bytes: vec![0; 4],
        })
    }
}
#[test]
fn stage_c_scroll_switch_cancel_dedup_and_shutdown() {
    CALLS.store(0, Ordering::SeqCst);
    MAX_ACTIVE.store(0, Ordering::SeqCst);
    let scheduler = Scheduler::new(controlled);
    scheduler.replace(0, &["blocked".into()]);
    let deadline = Instant::now() + Duration::from_secs(1);
    while ACTIVE.load(Ordering::SeqCst) == 0 {
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    for scope in 1..100 {
        let paths: Vec<_> = (0..500).map(|i| PathBuf::from(i.to_string())).collect();
        scheduler.replace(scope, &paths);
        assert!(scheduler.depth().0 <= QUEUE_LIMIT);
    }
    scheduler.replace(101, &["good".into(), "good".into()]);
    let deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let results: Vec<_> = scheduler.results().collect();
        if results.iter().any(|(scope, path, result)| {
            *scope == 101 && path == std::path::Path::new("good") && result.is_ok()
        }) {
            break;
        }
        assert!(Instant::now() < deadline);
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(MAX_ACTIVE.load(Ordering::SeqCst), 1);
    scheduler.replace(102, &["blocked".into()]);
    std::thread::sleep(Duration::from_millis(10));
    let start = Instant::now();
    drop(scheduler);
    assert!(start.elapsed() < Duration::from_millis(300));
    assert_eq!(ACTIVE.load(Ordering::SeqCst), 0);
}
