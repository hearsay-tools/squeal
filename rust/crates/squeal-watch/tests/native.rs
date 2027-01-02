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

    #[track_caller]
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

/// As one that a container made as root (032-1321).
#[test]
fn a_folder_that_nobody_may_open_stops_nothing_and_tells_when_it_opens() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let db = root.join("db");
    fs::create_dir(&db).unwrap();
    fs::write(db.join("x"), "1").unwrap();
    let mode = |mode| fs::set_permissions(&db, fs::Permissions::from_mode(mode)).unwrap();
    mode(0);
    let mut live = Live::start(root, WatchSpec::default());
    fs::write(root.join("file"), "1").unwrap();
    live.until(&["file"]);
    mode(0o755);
    live.until(&["db"]);
    fs::write(db.join("x"), "2").unwrap();
    live.until(&["db/x"]);
    mode(0);
    live.until(&["db"]);
    mode(0o755);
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

/// 032-1394. No reconcile tells of a folder that stays, so the folder itself must come.
#[test]
fn the_live_watch_takes_what_is_left_out_no_longer() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir_all(root.join("out/deep")).unwrap();
    let mut spec = WatchSpec::default();
    spec.excluded.extend(["out".into(), "gone".into()]);
    let mut live = Live::start(root, spec);
    for name in ["out", "gone"] {
        live.watch.exclude(Path::new(name), false).unwrap();
    }
    live.until(&["out"]);
    fs::write(root.join("out/deep/file"), "1").unwrap();
    live.until(&["out/deep/file"]);
    fs::create_dir(root.join("gone")).unwrap();
    live.until(&["gone"]);
    live.watch.exclude(Path::new("out"), true).unwrap();
    fs::write(root.join("out/deep/file"), "2").unwrap();
    fs::write(root.join("gone/file"), "1").unwrap();
    let seen = live.until(&["gone/file"]);
    assert!(!seen.iter().any(|p| p.starts_with("out/deep")), "{seen:?}");
}

/// 032-603. macOS has only the periodic pass for this.
#[cfg(target_os = "linux")]
#[test]
fn a_lockfile_behind_a_link_to_packages_is_news_and_nothing_else_there_is() {
    const LOCK: &str = "node_modules/.package-lock.json";
    const PNPM: &str = "node_modules/.pnpm/lock.yaml";
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    let [one, two] = ["one", "two"].map(|d| tmp.path().join(d));
    for dir in [&root, &one, &two.join(".pnpm")] {
        fs::create_dir_all(dir).unwrap();
    }
    let link = root.join("node_modules");
    symlink(&one, &link).unwrap();
    // With and without git ignoring the link itself.
    for ignored in [true, false] {
        let mut spec = WatchSpec::default();
        if ignored {
            spec.excluded.insert("node_modules".into());
        }
        spec.extra_files.extend([LOCK.into(), PNPM.into()]);
        let mut live = Live::start(&root, spec);
        fs::write(one.join("noise"), "x").unwrap();
        fs::write(one.join(".package-lock.json"), "1").unwrap();
        assert_eq!(live.until(&[LOCK]), [Path::new(LOCK)]);
        // npm writes a new file and renames it.
        fs::write(one.join("next"), "2").unwrap();
        fs::rename(one.join("next"), one.join(".package-lock.json")).unwrap();
        assert_eq!(live.until(&[LOCK]), [Path::new(LOCK)]);
        // Another target, whose files are news from then on, and the old no more.
        fs::remove_file(&link).unwrap();
        symlink(&two, &link).unwrap();
        fs::write(root.join("done"), "").unwrap();
        live.until(&["done"]);
        fs::write(one.join(".package-lock.json"), "3").unwrap();
        fs::write(two.join(".pnpm/lock.yaml"), "1").unwrap();
        assert_eq!(live.until(&[PNPM]), [Path::new(PNPM)]);
        // A real folder, and the link again.
        fs::remove_file(&link).unwrap();
        fs::create_dir(&link).unwrap();
        fs::remove_file(root.join("done")).unwrap();
        live.until(&["done"]);
        fs::write(root.join(LOCK), "4").unwrap();
        live.until(&[LOCK]);
        fs::remove_dir_all(&link).unwrap();
        symlink(&one, &link).unwrap();
        fs::write(root.join("done"), "").unwrap();
        live.until(&["done"]);
        fs::write(one.join(".package-lock.json"), "5").unwrap();
        assert_eq!(live.until(&[LOCK]), [Path::new(LOCK)]);
    }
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

/// 032-1385. Running tests make and remove their folders in such a one. That it is
/// there is an input of the tests, and only some of them list it.
#[test]
fn a_name_in_a_folder_is_news_if_a_test_lists_the_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let [held, listed] = ["out/held", "out/listed"];
    for dir in [held, listed] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let mut spec = WatchSpec {
        excluded: [PathBuf::from("out")].into(),
        extra_files: [held, listed].map(PathBuf::from).into(),
        listed: [PathBuf::from(listed)].into(),
        ..WatchSpec::default()
    };
    // FSEvents still tells of folders that were made just before the start.
    #[cfg(target_os = "macos")]
    std::thread::sleep(Duration::from_secs(2));
    let mut live = Live::start(root, spec.clone());
    for round in 0..3 {
        for dir in [held, listed] {
            fs::create_dir(root.join(dir).join(format!("made-{round}"))).unwrap();
            fs::write(root.join(dir).join("file"), "x").unwrap();
            fs::remove_file(root.join(dir).join("file")).unwrap();
        }
        let seen = live.until(&[listed]);
        assert!(
            seen.iter().all(|p| p == Path::new(listed)),
            "{round}: {seen:?}"
        );
    }
    // The folder itself goes, comes back and is another thing.
    fs::remove_dir_all(root.join(held)).unwrap();
    live.until(&[held]);
    fs::write(root.join(held), "a file").unwrap();
    live.until(&[held]);
    fs::remove_file(root.join(held)).unwrap();
    fs::create_dir(root.join(held)).unwrap();
    live.until(&[held]);
    // From now on a test lists it, and then no more.
    spec.listed.insert(held.into());
    live.watch.update(spec.clone()).unwrap();
    assert!(live.watch.drain(live.now).unwrap().reconcile);
    fs::write(root.join("out/held/new"), "x").unwrap();
    live.until(&[held]);
    spec.listed.remove(Path::new(held));
    live.watch.update(spec).unwrap();
    assert!(live.watch.drain(live.now).unwrap().reconcile);
    fs::write(root.join("out/held/newer"), "x").unwrap();
    fs::write(root.join("out/listed/newer"), "x").unwrap();
    let seen = live.until(&[listed]);
    assert!(!seen.contains(&held.into()), "{seen:?}");
}

/// 032-767: tests read these files of a nested checkout, and nothing else there.
#[test]
fn an_exact_input_in_a_nested_checkout_is_news_and_nothing_else_there_is() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    for dir in ["sub/.git", "sub/deep", "sub/other", "sub/inner/.git"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let inputs = ["sub/x", "sub/deep/y", "sub/inner/z", "sub/late/w"];
    let mut spec = WatchSpec::default();
    spec.extra_files.extend(inputs.map(PathBuf::from));
    let mut live = Live::start(&root, spec);
    let noise = |root: &Path| {
        for name in [
            "sub/.git/HEAD",
            "sub/a",
            "sub/deep/a",
            "sub/other/a",
            "sub/inner/a",
        ] {
            fs::write(root.join(name), "no input").unwrap();
        }
    };
    for text in ["created", "edited"] {
        noise(&root);
        fs::create_dir_all(root.join("sub/late")).unwrap();
        for name in inputs {
            fs::write(root.join(name), text).unwrap();
        }
        let seen = live.until(&inputs[..3]);
        let folders = ["sub", "sub/deep", "sub/inner", "sub/late"];
        let known = |p: &PathBuf| inputs.iter().chain(&folders).any(|n| p == Path::new(n));
        assert!(seen.iter().all(known), "{seen:?}");
    }
    // As a checkout of another commit does it.
    fs::write(root.join("sub/deep/new"), "replaced").unwrap();
    fs::rename(root.join("sub/deep/new"), root.join("sub/deep/y")).unwrap();
    live.until(&["sub/deep/y"]);
    fs::write(root.join("sub/late/w"), "in a folder that is new").unwrap();
    live.until(&["sub/late/w"]);
    fs::remove_file(root.join("sub/x")).unwrap();
    live.until(&["sub/x"]);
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

#[cfg(target_os = "linux")]
#[test]
fn entries_of_the_root_are_told_with_their_kind_also_where_nothing_is_watched() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("out")).unwrap();
    fs::write(root.join("file"), "").unwrap();
    let spec = WatchSpec {
        excluded: [PathBuf::from("out"), PathBuf::from("ignored")].into(),
        ..WatchSpec::default()
    };
    let mut live = Live::start(root, spec);
    live.watch.entries();
    fs::write(root.join("file"), "edit").unwrap();
    fs::write(root.join("out/x"), "").unwrap();
    assert!(live.watch.entries().names.is_empty());
    fs::rename(root.join("file"), root.join("aside")).unwrap();
    fs::rename(root.join("aside"), root.join("file")).unwrap();
    fs::create_dir(root.join("ignored")).unwrap();
    // What the replaced subscription still holds must not be lost.
    live.watch.update(WatchSpec::default()).unwrap();
    fs::remove_dir(root.join("ignored")).unwrap();
    let came = live.watch.entries();
    assert!(!came.lost);
    let told = came.names.iter();
    let told = told.map(|(name, kinds)| (name.to_str().unwrap(), kinds.file, kinds.folder));
    assert_eq!(
        told.collect::<Vec<_>>(),
        [
            ("aside", true, false),
            ("file", true, false),
            ("ignored", false, true)
        ]
    );
    // A look that failed gives them back: the next one has these and the newer.
    fs::create_dir(root.join("aside")).unwrap();
    let spec = WatchSpec {
        excluded: [PathBuf::from("out")].into(),
        ..WatchSpec::default()
    };
    live.watch.update(spec).unwrap();
    live.watch.return_entries(came);
    fs::write(root.join("new"), "").unwrap();
    let both = live.watch.entries();
    let kinds = |name: &str| both.names.get(Path::new(name)).map(|k| (k.file, k.folder));
    assert_eq!(kinds("file"), Some((true, false)));
    assert_eq!(kinds("aside"), Some((true, true)));
    assert_eq!(kinds("ignored"), Some((false, true)));
    assert_eq!(kinds("new"), Some((true, false)));
    assert!(!both.lost && !both.more);
    assert!(live.watch.entries().names.is_empty());
    live.watch.lose_entries();
    let lost = live.watch.entries();
    assert!(lost.lost && !lost.more);
    let more = squeal_watch::Entries { more: true, ..lost };
    live.watch.return_entries(more);
    let lost = live.watch.entries();
    assert!(lost.lost && lost.more);
}

#[cfg(target_os = "linux")]
#[test]
fn entries_of_the_root_are_all_told_behind_a_burst_of_others() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::write(root.join("file"), "").unwrap();
    let mut live = Live::start(root, WatchSpec::default());
    live.watch.entries();
    // More than one read of the queue.
    for _ in 0..1_000 {
        fs::write(root.join("other"), "").unwrap();
        fs::remove_file(root.join("other")).unwrap();
    }
    fs::rename(root.join("file"), root.join("aside")).unwrap();
    fs::rename(root.join("aside"), root.join("file")).unwrap();
    let came = live.watch.entries();
    let names: Vec<_> = came.names.keys().map(|n| n.to_str().unwrap()).collect();
    assert_eq!((names, came.lost), (vec!["aside", "file", "other"], false));
}

/// 032-762 again: a folder that somebody fills costs no look at everything.
#[test]
fn a_look_at_the_entries_of_the_root_loses_no_event_of_a_busy_folder() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    fs::create_dir(root.join("data")).unwrap();
    let mut live = Live::start(root, WatchSpec::default());
    live.watch.entries();
    let names: Vec<_> = (0..4_500).map(|n| format!("data/{n}")).collect();
    for name in &names {
        fs::write(root.join(name), "").unwrap();
    }
    for _ in 0..3 {
        live.watch.entries();
    }
    live.until(&names.iter().map(String::as_str).collect::<Vec<_>>());
}

/// 032-1220: the 30 s pass may be left out where an event tells of everything.
#[cfg(target_os = "linux")]
#[test]
fn a_regular_pass_may_wait_where_nothing_goes_unseen() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let mut watch = Watch::start(&root, WatchSpec::default(), 0).unwrap();
    let mut now = 0;
    let mut pass = |watch: &mut Watch, ms: u64| {
        now += ms;
        let batch = watch.drain(now).unwrap();
        assert!(batch.reconcile, "{batch:?}");
        watch.may_wait()
    };
    assert!(!pass(&mut watch, 0), "the first one");
    assert!(pass(&mut watch, 30_000));
    watch.request_reconcile();
    assert!(!pass(&mut watch, 1), "asked for");
    fs::write(root.join("file"), "").unwrap();
    assert!(!pass(&mut watch, 30_000), "with an event");
    assert!(pass(&mut watch, 30_000));

    // A folder behind a link to packages that is missing, and then there.
    let outside = tempfile::tempdir().unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    symlink(outside.path(), root.join("node_modules/dep")).unwrap();
    let mut spec = WatchSpec::default();
    spec.extra_files.insert("node_modules/dep/lib/input".into());
    watch.update(spec).unwrap();
    assert!(!pass(&mut watch, 1), "other rules");
    assert!(pass(&mut watch, 30_000));
    fs::create_dir(outside.path().join("lib")).unwrap();
    assert!(!pass(&mut watch, 30_000), "a folder without a watch");
}

/// 032-1284: only a pass that nothing but a finished run wants says so.
#[test]
fn a_pass_for_a_run_is_no_other_one() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    let mut watch = Watch::start(&root, WatchSpec::default(), 0).unwrap();
    let pass = |watch: &mut Watch, now: u64| {
        assert!(watch.drain(now).unwrap().reconcile);
        assert!(!watch.may_wait() || !watch.is_for_run());
        watch.is_for_run()
    };
    watch.look_after_run();
    assert!(!pass(&mut watch, 0), "the first one");
    assert!(!pass(&mut watch, 30_000), "a regular one");
    watch.look_after_run();
    assert!(pass(&mut watch, 30_001));
    for run_first in [true, false] {
        if run_first {
            watch.look_after_run();
        }
        watch.request_reconcile();
        if !run_first {
            watch.look_after_run();
        }
        assert!(!pass(&mut watch, 30_002), "somebody asks too");
    }
    assert!(!pass(&mut watch, 60_002), "nothing is left of it");
    // A run has read this one.
    let mut spec = WatchSpec::default();
    spec.extra_files.insert("ignored/input".into());
    watch.update_for_run(spec).unwrap();
    assert!(pass(&mut watch, 60_003));
    watch.request_reconcile();
    watch.update_for_run(WatchSpec::default()).unwrap();
    assert!(!pass(&mut watch, 60_004), "somebody asked before");
}

/// After a loss the watch can stand on another tree until it is made anew.
#[cfg(target_os = "linux")]
#[test]
fn no_pass_may_wait_after_a_loss() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap().join("root");
    fs::create_dir(&root).unwrap();
    let mut watch = Watch::start(&root, WatchSpec::default(), 0).unwrap();
    watch.drain(0).unwrap();
    fs::rename(&root, tmp.path().join("aside")).unwrap();
    fs::create_dir(&root).unwrap();
    assert!(watch.drain(30_000).unwrap().lost.is_some());
    assert!(!watch.may_wait());
    watch.drain(60_000).unwrap();
    assert!(!watch.may_wait());
    watch.update(WatchSpec::default()).unwrap();
    watch.drain(60_001).unwrap();
    assert!(!watch.may_wait());
    watch.drain(90_001).unwrap();
    assert!(watch.may_wait());
}

/// Others can write there, and no event tells.
#[cfg(target_os = "linux")]
#[test]
fn no_pass_may_wait_on_a_disk_that_is_not_known() {
    let mut watch = Watch::start(Path::new("/proc/self/fdinfo"), WatchSpec::default(), 0).unwrap();
    for now in [0, 30_000, 60_000] {
        assert!(watch.drain(now).unwrap().reconcile);
        assert!(!watch.may_wait());
    }
}

/// Mounts of its own need a user namespace, so the test `name` runs again in
/// one. True: this is that run.
#[cfg(target_os = "linux")]
fn in_own_mounts(name: &str) -> bool {
    const OWN: &str = "SQUEAL_TEST_OWN_MOUNTS";
    if std::env::var_os(OWN).is_some() {
        return true;
    }
    let inside = |args: &[&str]| {
        let mut cmd = std::process::Command::new("unshare");
        cmd.args(["--user", "--map-root-user", "--mount"]);
        cmd.args(args).env(OWN, "1").output()
    };
    if !inside(&["true"]).is_ok_and(|out| out.status.success()) {
        eprintln!("not tested: this host allows no user namespace");
        return false;
    }
    let exe = std::env::current_exe().unwrap();
    let out = inside(&[exe.to_str().unwrap(), "--exact", name, "--nocapture"]).unwrap();
    let said = String::from_utf8_lossy(&out.stdout);
    let good = out.status.success() && said.contains("1 passed");
    assert!(good, "{said}\n{}", String::from_utf8_lossy(&out.stderr));
    false
}

#[cfg(target_os = "linux")]
fn mount(args: &[&str], at: &Path) {
    let mut cmd = std::process::Command::new(args[0]);
    assert!(cmd.args(&args[1..]).arg(at).status().unwrap().success());
}

#[cfg(target_os = "linux")]
#[test]
fn what_is_mounted_over_a_watched_folder_is_a_loss() {
    if !in_own_mounts("what_is_mounted_over_a_watched_folder_is_a_loss") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path().canonicalize().unwrap();
    let (root, other, dep) = (tmp.join("root"), tmp.join("other"), tmp.join("dep"));
    for dir in [&root.join("src"), &root.join("node_modules"), &other, &dep] {
        fs::create_dir_all(dir).unwrap();
    }
    symlink(&dep, root.join("node_modules/dep")).unwrap();
    let spec = || {
        let mut spec = WatchSpec::default();
        spec.extra_files.insert("node_modules/dep/input".into());
        spec
    };
    let mut live = Live::start(&root, spec());
    let pass = |live: &mut Live| {
        live.now += 30_000;
        let batch = live.watch.drain(live.now).unwrap();
        assert!(batch.reconcile);
        (batch.lost.is_some(), live.watch.may_wait())
    };
    assert_eq!(pass(&mut live), (false, true));
    let bind = ["mount", "--bind", other.to_str().unwrap()];
    // Beside it, as those of a container are.
    let beside = tmp.join("rootless");
    fs::create_dir(&beside).unwrap();
    for change in [&bind[..], &["umount"]] {
        mount(change, &beside);
        assert_eq!(pass(&mut live), (false, true), "{change:?} beside");
    }
    for dir in [root.join("src"), dep, root.clone()] {
        for change in [&bind[..], &["umount", "--lazy"]] {
            mount(change, &dir);
            assert_eq!(pass(&mut live), (true, false), "{change:?} {dir:?}");
            assert!(live.watch.needs_rearm());
            live.watch.update(spec()).unwrap();
            live.now += 1;
            assert!(live.watch.drain(live.now).unwrap().lost.is_none());
            // The new watches are on what is there now.
            fs::write(dir.join("input"), "").unwrap();
            let name = if dir.ends_with("dep") {
                "node_modules/dep/input"
            } else if dir.ends_with("src") {
                "src/input"
            } else {
                "input"
            };
            live.until(&[name]);
            assert_eq!(pass(&mut live), (false, true), "after {change:?} {dir:?}");
        }
    }
    // One file: what is written to it is told in the folder that it is from.
    let (file, from) = (root.join("one"), other.join("one"));
    fs::write(&file, "").unwrap();
    fs::write(&from, "").unwrap();
    live.until(&["one"]);
    assert_eq!(pass(&mut live), (false, true));
    for (change, waits) in [
        (&["mount", "--bind", from.to_str().unwrap()][..], false),
        (&["umount"], true),
    ] {
        mount(change, &file);
        assert_eq!(pass(&mut live), (true, false), "{change:?}");
        live.watch.update(spec()).unwrap();
        live.now += 1;
        assert!(live.watch.drain(live.now).unwrap().lost.is_none());
        assert_eq!(pass(&mut live), (false, waits), "{change:?}");
    }
}

/// 032-1312. More exact inputs go to the watch that is there, but not where a
/// mount hides what it watches.
#[cfg(target_os = "linux")]
#[test]
fn one_more_input_after_a_mount_watches_what_is_there_now() {
    if !in_own_mounts("one_more_input_after_a_mount_watches_what_is_there_now") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path().canonicalize().unwrap();
    let (root, other) = (tmp.join("root"), tmp.join("other"));
    for dir in [&root.join("src"), &root.join("out"), &other] {
        fs::create_dir_all(dir).unwrap();
    }
    let mut spec = WatchSpec::default();
    spec.excluded.insert("out".into());
    let mut live = Live::start(&root, spec.clone());
    let bind = ["mount", "--bind", other.to_str().unwrap()];
    for (change, input) in [(&bind[..], "out/a"), (&["umount", "--lazy"], "out/b")] {
        mount(change, &root.join("src"));
        spec.extra_files.insert(input.into());
        live.watch.update(spec.clone()).unwrap();
        live.now += 1;
        let batch = live.watch.drain(live.now).unwrap();
        assert!(batch.reconcile && batch.lost.is_none() && !live.watch.needs_rearm());
        for name in ["src/file", input] {
            fs::write(root.join(name), "").unwrap();
        }
        live.until(&["src/file", input]);
    }
}

/// 032-1326. A mount changes no name, and no event tells of it.
#[cfg(target_os = "linux")]
#[test]
fn a_folder_under_a_mount_does_not_stand() {
    if !in_own_mounts("a_folder_under_a_mount_does_not_stand") {
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let tmp = tmp.path().canonicalize().unwrap();
    let (root, other) = (tmp.join("root"), tmp.join("other"));
    for dir in [&root.join("src/sub"), &other] {
        fs::create_dir_all(dir).unwrap();
    }
    let asked = ["src", "src/sub"].map(PathBuf::from).into();
    let bind = ["mount", "--bind", other.to_str().unwrap()];
    for dir in [root.join("src/sub"), root.join("src"), root.clone()] {
        for change in [&bind[..], &["umount", "--lazy"]] {
            for before in [true, false] {
                let mut watch = Watch::start(&root, WatchSpec::default(), 0).unwrap();
                watch.drain(0).unwrap();
                if before {
                    mount(change, &dir);
                    assert!(watch.standing().is_none(), "{change:?} {dir:?}");
                    mount(
                        if change == ["umount", "--lazy"] {
                            &bind
                        } else {
                            &["umount", "--lazy"]
                        },
                        &dir,
                    );
                } else {
                    assert!(watch.standing().is_some(), "{change:?} {dir:?}");
                    mount(change, &dir);
                    assert!(!watch.stood(&asked), "{change:?} {dir:?}");
                }
                assert!(watch.standing().is_none(), "it needs another watch");
            }
        }
    }
}
