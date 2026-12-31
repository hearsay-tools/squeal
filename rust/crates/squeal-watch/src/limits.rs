//! 032-916: the system refuses a watch. This thread's inotify calls count down
//! what the user has left, and the real kernel does the rest.
use super::{Batch, Limit, Watch, WatchSpec};
use rustix::fs::inotify::{self, CreateFlags, WatchFlags};
use rustix::io::Errno;
use std::cell::Cell;
use std::os::fd::{AsFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};
use std::{fs, thread};

thread_local! {
    /// Instances to give out, and folders in all of them.
    static LEFT: Cell<(usize, usize)> = const { Cell::new((usize::MAX, usize::MAX)) };
}
pub(super) fn left(instances: usize, folders: usize) {
    LEFT.set((instances, folders));
}
pub(super) fn folders_left() -> usize {
    LEFT.get().1
}

pub(super) fn init(flags: CreateFlags) -> Result<OwnedFd, Errno> {
    let (instances, folders) = LEFT.get();
    let instances = instances.checked_sub(1).ok_or(Errno::MFILE)?;
    LEFT.set((instances, folders));
    inotify::init(flags)
}

pub(super) fn add_watch(fd: impl AsFd, path: String, flags: WatchFlags) -> Result<i32, Errno> {
    let (instances, folders) = LEFT.get();
    let folders = folders.checked_sub(1).ok_or(Errno::NOSPC)?;
    LEFT.set((instances, folders));
    inotify::add_watch(fd, path, flags)
}

fn tree(folders: usize) -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for n in 0..folders {
        fs::create_dir(tmp.path().join(format!("d{n}"))).unwrap();
    }
    tmp
}

/// Whole passes only, and none before its time. Nothing is lost, which would
/// start each runner again.
#[track_caller]
fn whole(batch: Option<Batch>) {
    let batch = batch.unwrap();
    assert!(batch.reconcile && batch.lost.is_none(), "{batch:?}");
    assert!(batch.paths.is_empty(), "{batch:?}");
}

/// Real events, on a clock that never comes to a full pass.
fn hinted(watch: &mut Watch, now: &mut u64, path: &str) -> bool {
    let end = Instant::now() + Duration::from_millis(500);
    while Instant::now() < end {
        *now += 100;
        if let Some(batch) = watch.drain(*now) {
            assert!(!batch.reconcile && batch.lost.is_none(), "{batch:?}");
            if batch.paths.iter().any(|p| p == Path::new(path)) {
                return true;
            }
        }
        thread::sleep(Duration::from_millis(10));
    }
    false
}

fn excluding(path: &str) -> WatchSpec {
    WatchSpec {
        excluded: [PathBuf::from(path)].into(),
        ..WatchSpec::default()
    }
}

#[test]
fn without_a_watcher_the_full_passes_go_on_and_a_later_one_gets_it() {
    let tmp = tree(1);
    left(0, usize::MAX);
    let mut watch = Watch::start(tmp.path(), WatchSpec::default(), 0).unwrap();
    assert_eq!(watch.limit(), Some(Limit::Watchers));
    assert!(watch.blind() && watch.input().is_none());
    whole(watch.drain(0));
    // It sleeps until the next pass, and does not look 40 times a second.
    assert_eq!((watch.next_wake(), watch.due()), (30_000, 30_000));
    assert!(watch.drain(29_999).is_none());
    // New rules of a pass are kept, and are no error.
    watch.update(excluding("out")).unwrap();
    whole(watch.drain(30_000));
    assert!(watch.blind());

    // A hook wants a look now, the next one not again at once.
    let mut now = 40_000;
    assert!(watch.drain(now).is_none());
    watch.look_soon();
    assert_eq!(watch.due(), now);
    whole(watch.drain(now));
    watch.look_soon();
    assert_eq!(watch.due(), now + 1_000);
    now += 5_000;
    whole(watch.drain(now));

    // A pass that somebody asks for is no reason to try more often.
    left(9, usize::MAX);
    watch.request_reconcile();
    whole(watch.drain(now));
    assert!(watch.blind());
    now = watch.next_wake();
    while watch.blind() {
        whole(watch.drain(now));
        now = watch.due();
        assert!(now <= 300_000);
    }
    assert_eq!(watch.limit(), None);
    watch.look_soon();
    assert_eq!(watch.due(), now);
    now -= 25_000;
    fs::write(tmp.path().join("d0/a"), "edit").unwrap();
    assert!(hinted(&mut watch, &mut now, "d0/a"));
}

#[test]
fn a_large_tree_is_watched_in_part_until_there_is_room_for_all() {
    let tmp = tree(8);
    left(usize::MAX, 4);
    let mut watch = Watch::start(tmp.path(), WatchSpec::default(), 0).unwrap();
    assert_eq!(watch.limit(), Some(Limit::Folders));
    assert!(!watch.blind());
    whole(watch.drain(0));
    let mut now = 0;
    // The root is one of the four.
    let mut seen = 0;
    for n in 0..8 {
        let path = format!("d{n}/a");
        fs::write(tmp.path().join(&path), "edit").unwrap();
        seen += usize::from(hinted(&mut watch, &mut now, &path));
    }
    assert_eq!(seen, 3);

    // What the old part gives back is not enough for the whole tree.
    left(usize::MAX, 9);
    let mut now = watch.due();
    whole(watch.drain(now));
    assert_eq!(watch.limit(), None);
    for n in 0..8 {
        let path = format!("d{n}/b");
        fs::write(tmp.path().join(&path), "edit").unwrap();
        assert!(hinted(&mut watch, &mut now, &path), "{path}");
    }
}

#[test]
fn a_folder_that_comes_after_the_last_watch_is_no_loss() {
    let tmp = tree(1);
    left(usize::MAX, 2);
    let mut watch = Watch::start(tmp.path(), WatchSpec::default(), 0).unwrap();
    assert_eq!(watch.limit(), None);
    whole(watch.drain(0));
    let mut now = 0;
    fs::create_dir(tmp.path().join("new")).unwrap();
    assert!(hinted(&mut watch, &mut now, "new"));
    assert_eq!(watch.limit(), Some(Limit::Folders));
    fs::write(tmp.path().join("d0/a"), "edit").unwrap();
    assert!(hinted(&mut watch, &mut now, "d0/a"));
}

#[test]
fn new_rules_take_the_last_watcher_from_the_old_ones() {
    let tmp = tree(2);
    left(1, usize::MAX);
    let mut watch = Watch::start(tmp.path(), WatchSpec::default(), 0).unwrap();
    whole(watch.drain(0));
    // The new subscription cannot stand beside the old one. The instance
    // that this one gives back goes to somebody else.
    watch.update(excluding("d1")).unwrap();
    assert_eq!(watch.limit(), Some(Limit::Watchers));
    whole(watch.drain(1));

    left(1, usize::MAX);
    let mut now = watch.due();
    whole(watch.drain(now));
    assert_eq!(watch.limit(), None);
    fs::write(tmp.path().join("d0/a"), "edit").unwrap();
    fs::write(tmp.path().join("d1/a"), "edit").unwrap();
    assert!(hinted(&mut watch, &mut now, "d0/a"));
    assert!(!hinted(&mut watch, &mut now, "d1/a"));
}

#[test]
fn a_commit_tree_asks_for_no_watcher_and_another_error_still_ends_the_start() {
    let tmp = tree(1);
    left(0, 0);
    let mut watch = Watch::commit(tmp.path(), WatchSpec::default(), 0).unwrap();
    whole(watch.drain(0));
    assert_eq!((watch.limit(), watch.next_wake()), (None, u64::MAX));
    left(1, 1);
    let missing = tmp.path().join("missing");
    assert!(Watch::start(&missing, WatchSpec::default(), 0).is_err());
}

/// 032-910. What stood there and moved away and back is named, or unknown, or
/// nothing is named: then the caller looks at the times of the folder.
#[test]
fn entries_of_the_root_are_never_told_in_part() {
    let tmp = tree(1);
    let root = tmp.path();
    let file = |name: &str| {
        fs::write(root.join(name), "").unwrap();
        fs::remove_file(root.join(name)).unwrap();
    };
    let told = |watch: &mut Watch| {
        let came = watch.entries();
        let names = came.names.keys().map(|p| p.to_str().unwrap().to_owned());
        (names.collect::<Vec<_>>(), came.lost)
    };
    left(1, usize::MAX);
    let mut watch = Watch::start(root, WatchSpec::default(), 0).unwrap();
    whole(watch.drain(0));
    told(&mut watch);
    file("seen");
    assert_eq!(told(&mut watch), (vec!["seen".into()], false));

    // The old watcher goes, and there is no new one.
    file("before");
    watch.update(excluding("d0")).unwrap();
    assert!(watch.blind());
    file("unseen");
    assert_eq!(told(&mut watch).0, [""; 0]);
    file("unseen");
    left(9, usize::MAX);
    while watch.blind() {
        let now = watch.due();
        whole(watch.drain(now));
    }
    file("seen");
    assert!(told(&mut watch).1);
    file("seen");
    assert_eq!(told(&mut watch), (vec!["seen".into()], false));

    // The new one stands before the old one goes.
    left(9, usize::MAX);
    file("before");
    watch.update(WatchSpec::default()).unwrap();
    file("after");
    assert_eq!(
        told(&mut watch),
        (vec!["after".into(), "before".into()], false)
    );

    // A part of the tree. The root can be the part that is missing.
    left(9, 0);
    watch.update(excluding("d0")).unwrap();
    assert_eq!(watch.limit(), Some(Limit::Folders));
    file("unseen");
    assert_eq!(told(&mut watch).0, [""; 0]);
}

/// 032-1220: nobody tells of what a full pass finds here.
#[test]
fn no_pass_may_wait_at_a_limit() {
    for (instances, folders) in [(0, 0), (1, 2)] {
        let tmp = tree(3);
        left(instances, folders);
        let mut watch = Watch::start(tmp.path(), WatchSpec::default(), 0).unwrap();
        assert!(watch.limit().is_some());
        for _ in 0..4 {
            let now = watch.due();
            whole(watch.drain(now));
            assert!(!watch.may_wait());
        }
    }
}
