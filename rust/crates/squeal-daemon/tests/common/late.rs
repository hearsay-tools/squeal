//! macOS tells a watcher of a file some moments after it was written, also of
//! one from just before the watcher started. Linux tells at once.
use std::{
    io,
    path::Path,
    sync::atomic::{AtomicU32, Ordering},
    time::{Duration, Instant},
};

/// Longer than a hook has for its answer.
const WAIT: Duration = Duration::from_secs(5);

/// The system has told of all that was written until now. A watcher of `root`
/// that starts after this hears only of what comes. Nothing in `root` changes.
#[cfg(target_os = "macos")]
pub fn told(root: &Path) {
    use squeal_watch::{Watch, WatchSpec};
    static MARKS: AtomicU32 = AtomicU32::new(0);
    let n = MARKS.fetch_add(1, Ordering::Relaxed);
    let mark = format!("told-{}-{n}", std::process::id());
    let beside = root.parent().unwrap().canonicalize().unwrap();
    let mut watch = Watch::start(&beside, WatchSpec::default(), 0).unwrap();
    std::fs::write(beside.join(&mark), "").unwrap();
    let (by, mut now) = (Instant::now() + 2 * WAIT, 0);
    loop {
        now += 1_000;
        let batch = watch.drain(now);
        if batch.is_some_and(|b| b.paths.iter().any(|p| p == Path::new(&mark))) {
            break;
        }
        assert!(Instant::now() < by, "macOS never told of {mark}");
        std::thread::sleep(Duration::from_millis(2));
    }
    std::fs::remove_file(beside.join(mark)).unwrap();
}
#[cfg(not(target_os = "macos"))]
pub fn told(_: &Path) {}

/// A call to a running engine after an edit of the test. On macOS the engine
/// can hear of the edit during the call. It then refuses, "moved, ask again",
/// and this asks again, as the hooks do. A test about that refusal, or without
/// an edit before the call, calls the engine itself.
#[allow(dead_code)]
#[track_caller]
pub fn beside_edit<T>(mut ask: impl FnMut() -> io::Result<T>) -> T {
    static REFUSED: AtomicU32 = AtomicU32::new(0);
    let by = Instant::now() + WAIT;
    loop {
        match ask() {
            Err(e)
                if cfg!(target_os = "macos")
                    && e.kind() == io::ErrorKind::WouldBlock
                    && Instant::now() < by =>
            {
                let n = REFUSED.fetch_add(1, Ordering::Relaxed) + 1;
                eprintln!("beside an edit: asked again, {n} in this program");
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result.unwrap(),
        }
    }
}
