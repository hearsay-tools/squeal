//! 032-540: which operations wait for the lock of the routes' folder, and for how long.
use super::*;
use std::{
    fs::File,
    sync::atomic::{AtomicBool, Ordering},
    thread,
    time::{Duration, Instant},
};

fn locked(f: &Fixture) -> File {
    let dir = File::open(&f.sessions).unwrap();
    dir.try_lock().unwrap();
    dir
}

/// The files of `prefix` in the routes' folder.
fn files(f: &Fixture, prefix: &str) -> Vec<PathBuf> {
    let all = fs::read_dir(&f.sessions).unwrap().flatten();
    all.map(|e| e.path())
        .filter(|p| p.file_name().unwrap().to_str().unwrap().starts_with(prefix))
        .collect()
}

fn until(mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "never came");
        thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_route_that_is_as_it_should_be_is_read_and_kept_without_the_lock() {
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let at = routes.locate(&".".into()).unwrap();
    routes.set(&"s".into(), &at);
    let before = files(&f, "roots-v1-")[0].metadata().unwrap();
    let _held = locked(&f);
    assert_eq!(routes.get(&"s".into()).unwrap().root, at.root);
    routes.set(&"s".into(), &at);
    routes.forget(&"s\0child".into());
    routes.forget(&"other".into());
    assert!(routes.get(&"other".into()).is_none());
    assert!(routes.take_error().is_none());
    // Not written again either.
    use std::os::unix::fs::MetadataExt;
    let after = files(&f, "roots-v1-")[0].metadata().unwrap();
    assert_eq!(before.ino(), after.ino());
}

#[test]
fn a_change_waits_until_the_given_moment_and_not_beyond_it() {
    let f = Fixture::new();
    let at = f.open(&f.root).locate(&".".into()).unwrap();
    let held = locked(&f);
    let began = Instant::now();
    let mut short = f.open(&f.root).until(began + Duration::from_millis(600));
    short.set(&"s".into(), &at);
    assert_eq!(
        short.take_error().unwrap().kind(),
        std::io::ErrorKind::WouldBlock
    );
    assert!(began.elapsed() >= Duration::from_millis(600));
    assert!(short.get(&"s".into()).is_none() && files(&f, ".routes-").is_empty());
    let mut long = f
        .open(&f.root)
        .until(Instant::now() + Duration::from_secs(20));
    thread::scope(|s| {
        let change = s.spawn(|| long.set(&"s".into(), &at));
        thread::sleep(Duration::from_millis(400));
        assert!(!change.is_finished());
        held.unlock().unwrap();
    });
    assert!(long.take_error().is_none());
    assert_eq!(long.get(&"s".into()).unwrap().root, at.root);
}

/// The disk is waited for before the lock, so a slow one holds up no other session. A sibling's
/// change that came between is kept.
#[test]
fn the_new_snapshot_is_written_before_the_lock_and_again_after_a_siblings_change() {
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let at = routes.locate(&".".into()).unwrap();
    routes.set(&"s".into(), &at);
    let file = files(&f, "roots-v1-").remove(0);
    let alone = fs::read(&file).unwrap();
    routes.set(&"s\0sibling".into(), &at);
    let beside = fs::read(&file).unwrap();
    fs::write(&file, alone).unwrap();

    let held = locked(&f);
    let mut child = f
        .open(&f.root)
        .until(Instant::now() + Duration::from_secs(20));
    thread::scope(|s| {
        let change = s.spawn(|| child.set(&"s\0child".into(), &at));
        until(|| !files(&f, ".routes-").is_empty());
        assert!(!change.is_finished());
        // As a sibling's change does: a new file under the name.
        let other = f.sessions.join("other");
        fs::write(&other, &beside).unwrap();
        fs::set_permissions(&other, fs::Permissions::from_mode(0o600)).unwrap();
        fs::rename(&other, &file).unwrap();
        held.unlock().unwrap();
    });
    assert!(child.take_error().is_none());
    for key in ["s", "s\0sibling", "s\0child"] {
        assert_eq!(routes.get(&key.into()).unwrap().root, at.root, "{key:?}");
    }
    assert!(files(&f, ".routes-").is_empty());
}

#[test]
fn a_reader_beside_changes_sees_every_kept_route_and_no_error() {
    let f = Fixture::new();
    let mut routes = f.open(&f.root);
    let at = routes.locate(&".".into()).unwrap();
    routes.set(&"s".into(), &at);
    let done = AtomicBool::new(false);
    thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                let mut reader = f.open(&f.root);
                while !done.load(Ordering::Acquire) {
                    let kept = reader.get(&"s".into());
                    assert!(reader.take_error().is_none() && kept.is_some());
                }
            });
        }
        for _ in 0..150 {
            routes.set(&"s\0child".into(), &at);
            routes.forget(&"s\0child".into());
        }
        done.store(true, Ordering::Release);
    });
    assert!(routes.take_error().is_none());
}
