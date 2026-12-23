use squeal_watch::{Watch, WatchSpec};
use std::fs;
use std::os::unix::fs::{MetadataExt, symlink};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

// A virtual debounce clock, but real native queues. No periodic or recovery
// pass can satisfy an assertion about a particular path.
struct Live {
    watch: Watch,
    now: u64,
}

impl Live {
    fn start(root: &Path, spec: WatchSpec) -> Self {
        let mut watch = Watch::start(root, spec, 0).unwrap();
        let first = watch.drain(0).unwrap();
        assert!(first.reconcile && first.lost.is_none(), "{first:?}");
        Self { watch, now: 0 }
    }

    fn until(&mut self, wanted: &[&str]) -> Vec<PathBuf> {
        let end = Instant::now() + Duration::from_secs(5);
        let mut seen = Vec::new();
        loop {
            self.now += 100;
            if let Some(batch) = self.watch.drain(self.now) {
                assert!(batch.lost.is_none(), "{batch:?}");
                seen.extend(batch.paths);
                if wanted
                    .iter()
                    .all(|p| seen.iter().any(|s| s == Path::new(p)))
                {
                    return seen;
                }
            }
            assert!(Instant::now() < end, "missing {wanted:?}, saw {seen:?}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

#[test]
fn native_create_edit_rename_replace_delete_and_new_subtree() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut live = Live::start(root, WatchSpec::default());
    let file = root.join("file");
    fs::write(&file, "create").unwrap();
    live.until(&["file"]);
    fs::write(&file, "edit").unwrap();
    live.until(&["file"]);
    let temp = root.join("file.tmp.123.abc");
    fs::write(&temp, "replace").unwrap();
    fs::rename(&temp, &file).unwrap();
    live.until(&["file"]);
    fs::rename(&file, root.join("renamed")).unwrap();
    live.until(&["file", "renamed"]);
    fs::remove_file(root.join("renamed")).unwrap();
    live.until(&["renamed"]);
    fs::create_dir_all(root.join("sub/deep")).unwrap();
    fs::write(root.join("sub/deep/initial"), "early").unwrap();
    live.until(&["sub"]);
    fs::write(root.join("sub/deep/later"), "after watch").unwrap();
    live.until(&["sub/deep/later"]);
}

#[test]
fn exclusions_can_change_and_never_grant_a_symlink_or_nested_checkout() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    for dir in ["ignored", "nested/.git", ".git"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    symlink(tmp.path(), root.join("escape")).unwrap();
    let mut spec = WatchSpec::default();
    spec.excluded.insert("ignored".into());
    spec.extra_files.insert("ignored/input".into());
    let mut live = Live::start(&root, spec);
    for name in [
        "ignored/out",
        "nested/other",
        ".git/no",
        "escape/outside",
        "ignored/input",
    ] {
        fs::write(root.join(name), "change").unwrap();
    }
    let seen = live.until(&["ignored/input"]);
    // FSEvents can also report the boundary entries themselves. A hint
    // for a symlink or checkout is valid; a hint inside either is not.
    let allowed = ["ignored/input", "escape", "nested"].map(Path::new);
    assert!(
        seen.iter().all(|p| allowed.contains(&p.as_path())),
        "{seen:?}"
    );
    live.watch.update(WatchSpec::default()).unwrap();
    assert!(live.watch.drain(live.now).unwrap().reconcile);
    fs::write(root.join("ignored/out"), "visible").unwrap();
    live.until(&["ignored/out"]);
}

#[test]
fn external_hard_link_writes_reach_every_registered_name() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    fs::create_dir(&root).unwrap();
    let other = tmp.path().join("other");
    fs::write(&other, "one").unwrap();
    let mut spec = WatchSpec::default();
    for name in ["first", "second"] {
        fs::hard_link(&other, root.join(name)).unwrap();
        spec.hard_links
            .insert(name.into(), fs::metadata(&other).unwrap().ino());
    }
    let mut live = Live::start(&root, spec);
    fs::write(&other, "two").unwrap();
    live.until(&["first", "second"]);
}

#[test]
fn setup_failure_is_visible_and_teardown_needs_no_events() {
    let tmp = tempfile::tempdir().unwrap();
    assert!(Watch::start(&tmp.path().join("gone"), WatchSpec::default(), 0).is_err());
    let mut spec = WatchSpec::default();
    spec.hard_links.insert("missing".into(), 1);
    assert!(Watch::start(tmp.path(), spec, 0).is_err());
    let end = Instant::now() + Duration::from_secs(5);
    for _ in 0..8 {
        let live = Live::start(tmp.path(), WatchSpec::default());
        drop(live);
        assert!(Instant::now() < end);
    }
}

#[test]
fn gitfile_appearing_under_a_live_watch_makes_its_subtree_opaque() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("child")).unwrap();
    let mut live = Live::start(root, WatchSpec::default());
    fs::write(root.join("child/.git"), "gitdir: ../elsewhere").unwrap();
    fs::write(root.join("child/private"), "hidden").unwrap();
    fs::write(root.join("outer"), "visible").unwrap();
    let paths = live.until(&["outer"]);
    assert!(!paths.contains(&"child/private".into()));
    fs::remove_file(root.join("child/.git")).unwrap();
    fs::write(root.join("child/public"), "visible").unwrap();
    live.until(&["child/public"]);
}

#[test]
fn invalid_updates_keep_the_old_watch_and_never_follow_links() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    fs::create_dir(&root).unwrap();
    let outside = tmp.path().join("other");
    fs::write(&outside, "outside").unwrap();
    symlink(tmp.path(), root.join("escape")).unwrap();
    symlink(&outside, root.join("file")).unwrap();
    let inode = fs::metadata(&outside).unwrap().ino();
    let mut live = Live::start(&root, WatchSpec::default());
    for name in ["../other", "file", "escape/other"] {
        let mut bad = WatchSpec::default();
        bad.hard_links.insert(name.into(), inode);
        assert!(live.watch.update(bad).is_err());
        assert!(live.watch.drain(live.now).unwrap().reconcile);
    }
    fs::write(root.join("safe"), "still active").unwrap();
    live.until(&["safe"]);
}

#[cfg(target_os = "linux")]
#[test]
fn moving_the_watched_root_signals_loss_and_same_rules_can_rearm_it() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    fs::create_dir(&root).unwrap();
    let mut live = Live::start(&root, WatchSpec::default());
    fs::rename(&root, tmp.path().join("old")).unwrap();
    fs::create_dir(&root).unwrap();
    let batch = live.watch.drain(0).unwrap();
    assert!(batch.reconcile && batch.lost.is_some());
    live.watch.update(WatchSpec::default()).unwrap();
    assert!(live.watch.drain(0).unwrap().reconcile);
    fs::write(root.join("replacement"), "fresh").unwrap();
    fs::write(tmp.path().join("old/outside"), "outside").unwrap();
    assert_eq!(live.until(&["replacement"]), [Path::new("replacement")]);
}

#[test]
fn inode_replacement_rejects_stale_observations_and_rearms_after_update() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    fs::create_dir(&root).unwrap();
    let file = root.join("name");
    let old = tmp.path().join("alias");
    let new = tmp.path().join("alias2");
    fs::write(&old, "first").unwrap();
    fs::write(&new, "second").unwrap();
    let spec = |p: &Path| {
        let mut spec = WatchSpec::default();
        spec.hard_links
            .insert("name".into(), fs::metadata(p).unwrap().ino());
        spec
    };
    fs::hard_link(&old, &file).unwrap();
    let mut live = Live::start(&root, spec(&old));
    fs::remove_file(&file).unwrap();
    fs::hard_link(&new, &file).unwrap();
    live.until(&["name"]);
    assert!(Watch::start(&root, spec(&old), 0).is_err());
    live.watch.update(spec(&new)).unwrap();
    assert!(live.watch.drain(live.now).unwrap().reconcile);
    fs::write(&new, "external").unwrap();
    live.until(&["name"]);
}

/// Names that the rules exclude can fill several reads before an edit.
#[test]
#[cfg(target_os = "linux")]
fn stirred_reads_the_queue_to_its_end() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("ignored")).unwrap();
    fs::write(root.join("test.mjs"), "before").unwrap();
    let mut spec = WatchSpec::default();
    spec.excluded.insert("ignored".into());
    // An exact input keeps its excluded directory subscribed.
    spec.extra_files.insert("ignored/keep".into());
    let mut live = Live::start(root, spec);
    assert!(!live.watch.stirred());
    let noise = || {
        for i in 0..1000 {
            fs::write(root.join(format!("ignored/out-{i}")), "noise").unwrap();
        }
    };
    noise();
    assert!(!live.watch.stirred());
    noise();
    fs::write(root.join("test.mjs"), "after").unwrap();
    assert!(live.watch.stirred());
    live.until(&["test.mjs"]);
}
