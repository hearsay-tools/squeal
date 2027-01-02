//! 032-1312: more exact inputs, and the watch that is there goes on.
use super::limits::{folders_left, left};
use super::{Limit, Watch, WatchSpec};
use std::collections::BTreeSet;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

const ALL: usize = usize::MAX;

fn spec(excluded: &[&str], extra: &[&str]) -> WatchSpec {
    WatchSpec {
        excluded: excluded.iter().map(PathBuf::from).collect(),
        extra_files: extra.iter().map(PathBuf::from).collect(),
        ..WatchSpec::default()
    }
}

/// 40 folders, and `out` with `a` and `b` in it, which git ignores.
fn tree() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for n in 0..40 {
        fs::create_dir(tmp.path().join(format!("d{n}"))).unwrap();
    }
    for dir in ["out/a", "out/b"] {
        fs::create_dir_all(tmp.path().join(dir)).unwrap();
    }
    tmp
}

fn start(root: &Path, spec: WatchSpec) -> Watch {
    left(ALL, ALL);
    let mut watch = Watch::start(root, spec, 0).unwrap();
    assert!(watch.drain(0).unwrap().reconcile);
    watch
}

/// As a launch does it.
fn note(watch: &mut Watch, root: &Path, dir: &str) {
    let open = fs::File::open(root.join(dir)).unwrap();
    watch.note(Path::new(dir), &open.into());
}

/// The paths that are news now. An event is there when the call returns.
fn news(watch: &mut Watch, now: &mut u64) -> BTreeSet<PathBuf> {
    let mut paths = BTreeSet::new();
    for _ in 0..8 {
        *now += 200;
        paths.extend(watch.drain(*now).into_iter().flat_map(|batch| {
            assert!(batch.lost.is_none(), "{batch:?}");
            batch.paths
        }));
    }
    paths
}

#[test]
fn one_more_input_costs_its_own_folders_and_a_full_pass() {
    let tmp = tree();
    let root = tmp.path();
    let mut watch = start(root, spec(&["out"], &["d1/in"]));
    // An edit that no batch has told is for the full pass, as before.
    fs::write(root.join("d2/early"), "").unwrap();
    left(0, 9);
    watch
        .update(spec(&["out"], &["d1/in", "out/a/in"]))
        .unwrap();
    assert_eq!((watch.limit(), folders_left()), (None, 7));
    // Between the read and the watch: nobody tells, and the pass is due.
    let batch = watch.drain(0).unwrap();
    assert!(batch.reconcile && batch.lost.is_none(), "{batch:?}");
    let mut now = 0;
    for name in ["out/a/in", "out/a/other", "out/b/in", "d3/file"] {
        fs::write(root.join(name), "").unwrap();
    }
    let told = ["d3/file", "out/a/in"].map(PathBuf::from);
    assert_eq!(news(&mut watch, &mut now), told.into());

    // In a folder that is watched, and a name that is not there.
    left(0, 0);
    let names = ["d1/in", "out/a/in", "out/a/more", "d4/none", "gone/none"];
    watch.update(spec(&["out"], &names)).unwrap();
    assert_eq!(watch.limit(), None);
    assert!(watch.drain(now).unwrap().reconcile);
    left(0, 1);
    fs::create_dir(root.join("gone")).unwrap();
    assert!(news(&mut watch, &mut now).contains(Path::new("gone")));
    for name in ["out/a/more", "gone/none"] {
        fs::write(root.join(name), "").unwrap();
    }
    let told = ["gone/none", "out/a/more"].map(PathBuf::from);
    assert_eq!(news(&mut watch, &mut now), told.into());
}

/// 032-1321. Nobody may open the folder that the new name is in. That is no
/// reason for a second watch, and the folder above tells when it opens.
#[test]
fn one_more_input_in_a_closed_folder_costs_no_second_watch_and_is_told_later() {
    use std::os::unix::fs::PermissionsExt;
    let mode = |dir: &Path, mode| {
        fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
    };
    for dir in ["out/a", "d3"] {
        let tmp = tree();
        let root = tmp.path();
        let name = format!("{dir}/in");
        mode(&root.join(dir), 0);
        let mut watch = start(root, spec(&["out"], &["d1/in"]));
        left(0, 2);
        watch
            .update(spec(&["out"], &["d1/in", name.as_str()]))
            .unwrap();
        assert_eq!(watch.limit(), None, "{dir}");
        assert!(watch.drain(0).unwrap().reconcile);
        left(0, 9);
        let mut now = 0;
        mode(&root.join(dir), 0o755);
        // In a folder that git ignores a full pass is the news.
        let told = (0..8).any(|_| {
            now += 200;
            watch.drain(now).is_some_and(|batch| {
                assert!(batch.lost.is_none(), "{batch:?}");
                batch.reconcile || batch.paths.iter().any(|p| p == Path::new(dir))
            })
        });
        assert!(told, "{dir}");
        fs::write(root.join(&name), "").unwrap();
        let told = news(&mut watch, &mut now);
        assert!(told.contains(Path::new(&name)), "{dir} {told:?}");
    }
}

/// Fewer names, other exclusions and hard links need another subscription.
#[test]
fn other_rules_replace_the_watch() {
    let tmp = tree();
    let root = tmp.path();
    let old = spec(&["out"], &["out/a/in", "d1/in", "z"]);
    let mut links = spec(&["out"], &["out/a/in", "d1/in", "d2/in", "z"]);
    fs::write(root.join("d2/in"), "").unwrap();
    fs::hard_link(root.join("d2/in"), root.join("d3/in")).unwrap();
    let inode = std::os::unix::fs::MetadataExt::ino(&fs::metadata(root.join("d2/in")).unwrap());
    links.hard_links.insert("d2/in".into(), inode);
    for new in [
        spec(&["out"], &["out/a/in"]),
        spec(&["out"], &["d1/in"]),
        spec(&["out"], &["d1/in", "out/a", "out/a/in/deep", "z"]),
        spec(&["out"], &["out/a/in", "d1/in", "d2/in"]),
        spec(&["out"], &["out/a/in", "d2/in", "z"]),
        spec(&["out", "d1"], &["out/a/in", "d1/in", "d2/in", "z"]),
        spec(&[], &["out/a/in", "d1/in", "d2/in", "z"]),
        links,
    ] {
        let mut watch = start(root, old.clone());
        left(1, 1_000);
        watch.update(new).unwrap();
        assert_eq!(watch.limit(), None);
        assert!((950..960).contains(&folders_left()), "{}", folders_left());
        assert!(watch.drain(0).unwrap().reconcile);
    }
}

#[test]
fn no_watch_left_for_one_more_input_is_a_limit_as_before() {
    let tmp = tree();
    let root = tmp.path();
    for room in [0, 1] {
        let mut watch = start(root, spec(&["out"], &[]));
        left(9, room);
        watch.update(spec(&["out"], &["out/a/in"])).unwrap();
        assert_eq!(watch.limit(), Some(Limit::Folders));
        assert!(watch.drain(0).unwrap().reconcile);
        // It comes back with all of them.
        left(9, 1_000);
        let mut now = watch.due();
        assert!(watch.drain(now).unwrap().reconcile);
        assert_eq!(watch.limit(), None);
        fs::write(root.join("out/a/in"), room.to_string()).unwrap();
        let told = news(&mut watch, &mut now);
        assert_eq!(told, [PathBuf::from("out/a/in")].into());
    }
}

/// The limit came with a new folder, and no batch has said so yet.
#[test]
fn a_limit_that_was_only_read_so_far_replaces_the_watch() {
    let tmp = tree();
    let root = tmp.path();
    let mut watch = start(root, spec(&["out"], &[]));
    left(9, 0);
    fs::create_dir(root.join("late")).unwrap();
    watch.entries(); // reads all events
    assert_eq!(watch.limit(), None);
    left(9, 1_000);
    watch.update(spec(&["out"], &["out/a/in"])).unwrap();
    assert!((900..970).contains(&folders_left()), "{}", folders_left());
    assert!(watch.drain(0).unwrap().reconcile);
    for name in ["late/file", "out/a/in"] {
        fs::write(root.join(name), "").unwrap();
    }
    let told = ["late/file", "out/a/in"].map(PathBuf::from);
    assert_eq!(news(&mut watch, &mut 0), told.into());
}

/// Events are lost, and then a new input comes before a batch says so.
#[test]
fn a_loss_before_one_more_input_is_still_told_and_replaces_the_watch() {
    let tmp = tree();
    let root = tmp.path();
    let mut watch = start(root, spec(&["out"], &[]));
    let most = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap();
    let most: usize = most.trim().parse().unwrap();
    assert!(most < 100_000, "{most}");
    // Each opened, written and closed, and two in turn are never one event.
    let files = ["d1/a", "d1/b"].map(|f| root.join(f));
    for n in 0..most {
        fs::write(&files[n % 2], "").unwrap();
    }
    fs::create_dir(root.join("d1/unseen")).unwrap();
    let new = spec(&["out"], &["out/a/in"]);
    left(9, 1_000);
    watch.update(new.clone()).unwrap();
    let lost = (0..99).any(|_| watch.drain(0).is_some_and(|batch| batch.lost.is_some()));
    assert!(lost && !watch.may_wait());
    // The pass that follows brings the same rules.
    watch.update(new).unwrap();
    assert!((900..970).contains(&folders_left()), "{}", folders_left());
    assert!(watch.drain(0).unwrap().reconcile);
    fs::write(root.join("d1/unseen/file"), "").unwrap();
    assert!(news(&mut watch, &mut 0).contains(Path::new("d1/unseen/file")));
}

#[test]
fn a_tree_that_stands_elsewhere_is_no_longer_the_one_to_add_to() {
    let tmp = tempfile::tempdir().unwrap();
    let above = tmp.path().join("above");
    let root = above.join("root");
    fs::create_dir_all(root.join("out")).unwrap();
    let mut watch = start(&root, spec(&["out"], &[]));
    fs::rename(&above, tmp.path().join("aside")).unwrap();
    fs::create_dir_all(root.join("out")).unwrap();
    watch.update(spec(&["out"], &["out/in"])).unwrap();
    assert!(watch.drain(0).unwrap().reconcile);
    for name in ["file", "out/in"] {
        fs::write(root.join(name), "").unwrap();
    }
    let told = ["file", "out/in"].map(PathBuf::from);
    assert_eq!(news(&mut watch, &mut 0), told.into());
}

/// What a run asks: a name that never came, in a folder that has been watched
/// all the time, also where the folder tells more from now on.
#[test]
fn what_never_came_is_still_known_after_one_more_input() {
    let tmp = tree();
    let root = tmp.path();
    let mut watch = start(root, spec(&["out"], &[]));
    for dir in ["out", "out/a", "out/b"] {
        note(&mut watch, root, dir);
    }
    let mark = watch.mark();
    let never = |watch: &mut Watch, mark| {
        let names = ["d1/not", "out/not", "out/a/not", "out/a/came", "out/b/not"];
        let never = watch.never(names.map(|n| (PathBuf::from(n), mark)).into_iter());
        never.into_iter().collect::<BTreeSet<_>>()
    };
    fs::write(root.join("out/a/came"), "").unwrap();
    fs::remove_file(root.join("out/a/came")).unwrap();
    left(0, 9);
    watch.update(spec(&["out"], &["out/a/in"])).unwrap();
    assert_eq!(watch.limit(), None);
    let all = ["d1/not", "out/a/not", "out/b/not", "out/not"].map(PathBuf::from);
    assert_eq!(never(&mut watch, mark), all.clone().into());
    fs::write(root.join("out/a/in"), "").unwrap();
    let batch = watch.drain(0).unwrap();
    assert!(batch.reconcile && batch.paths == [Path::new("out/a/in")]);
    // Another folder has the name now, and nobody has told of it yet.
    let new = root.join("d1/new");
    fs::create_dir(&new).unwrap();
    fs::rename(root.join("out/b"), root.join("d1/b")).unwrap();
    fs::rename(&new, root.join("out/b")).unwrap();
    watch
        .update(spec(&["out"], &["out/a/in", "out/b/in"]))
        .unwrap();
    assert!(!never(&mut watch, mark).contains(Path::new("out/b/not")));
    let mark = watch.mark();
    assert!(never(&mut watch, mark).contains(Path::new("out/b/not")));
}

/// `out/b` is another folder than the one that was noted, and so is `c` in it.
#[test]
fn what_is_noted_below_a_folder_that_was_replaced_says_nothing_of_the_new_one() {
    let tmp = tree();
    let root = tmp.path();
    for dir in ["out/b/c", "new/c"] {
        fs::create_dir_all(root.join(dir)).unwrap();
    }
    let mut watch = start(root, spec(&["out"], &[]));
    for dir in ["out", "out/b", "out/b/c"] {
        note(&mut watch, root, dir);
    }
    fs::rename(root.join("out/b"), root.join("aside")).unwrap();
    fs::rename(root.join("new"), root.join("out/b")).unwrap();
    watch.entries(); // reads all events
    left(0, 9);
    watch.update(spec(&["out"], &["out/b/in"])).unwrap();
    assert_eq!(watch.limit(), None);
    let mark = watch.mark();
    fs::write(root.join("out/b/c/came"), "").unwrap();
    fs::remove_file(root.join("out/b/c/came")).unwrap();
    let names = ["out/b/c/came", "out/b/c/not"].map(PathBuf::from);
    let never = watch.never(names.map(|n| (n, mark)).into_iter());
    assert_eq!(never, [PathBuf::from("out/b/c/not")].into());

    // Nothing is named `c` in the next one, until later.
    let mut watch = start(root, spec(&["out"], &[]));
    for dir in ["out", "out/b", "out/b/c"] {
        note(&mut watch, root, dir);
    }
    fs::rename(root.join("out/b"), root.join("again")).unwrap();
    fs::create_dir(root.join("out/b")).unwrap();
    watch.entries();
    watch.update(spec(&["out"], &["out/in"])).unwrap();
    fs::create_dir(root.join("out/b/c")).unwrap();
    note(&mut watch, root, "out/b");
    let mark = watch.mark();
    let name = [(PathBuf::from("out/b/c/came"), mark)];
    assert!(watch.never(name.into_iter()).is_empty());
}

/// A folder behind a link to packages that came is no longer one that nobody
/// tells of.
#[test]
fn a_folder_that_came_behind_a_link_is_watched_with_the_next_input() {
    let tmp = tree();
    let (root, far) = (tmp.path().join("work"), tmp.path().join("far"));
    fs::create_dir(&root).unwrap();
    fs::create_dir(&far).unwrap();
    symlink(&far, root.join("node_modules")).unwrap();
    let late = "node_modules/late/in";
    let mut watch = start(&root, spec(&["node_modules"], &[late]));
    fs::create_dir(far.join("late")).unwrap();
    left(0, 9);
    let names = [late, "node_modules/in"];
    watch.update(spec(&["node_modules"], &names)).unwrap();
    assert!(watch.drain(0).unwrap().reconcile);
    assert!(watch.drain(30_000).unwrap().reconcile && watch.may_wait());
    for name in names {
        fs::write(root.join(name), "").unwrap();
    }
    let told = news(&mut watch, &mut 30_000);
    assert_eq!(told, names.map(PathBuf::from).into());
}

/// No event tells that another folder is behind the link now. With each new
/// input the next one is watched, as a whole new watch did it.
#[test]
fn a_folder_that_was_replaced_behind_a_link_is_watched_with_any_new_input() {
    for later in [false, true] {
        let tmp = tree();
        let (root, far) = (tmp.path().join("work"), tmp.path().join("far"));
        for dir in ["work/d1", "far/in", "next/in"] {
            fs::create_dir_all(tmp.path().join(dir)).unwrap();
        }
        symlink(&far, root.join("node_modules")).unwrap();
        let names = ["node_modules/state", "node_modules/in/state"];
        let two = [names[0], names[1], "d1/two"];
        let three = [names[0], names[1], "d1/two", "d1/three"];
        let mut watch = start(&root, spec(&["node_modules"], &names));
        let mut now = 0;
        fs::rename(&far, tmp.path().join("aside")).unwrap();
        if later {
            // An input that comes while nothing is there.
            watch.update(spec(&["node_modules"], &two)).unwrap();
            assert!(watch.drain(now).unwrap().reconcile);
        }
        fs::rename(tmp.path().join("next"), &far).unwrap();
        left(0, 9);
        watch.update(spec(&["node_modules"], &three)).unwrap();
        assert_eq!(watch.limit(), None);
        assert!(watch.drain(now).unwrap().reconcile);
        for name in names {
            fs::write(root.join(name), "").unwrap();
        }
        // The one before says nothing any more.
        fs::write(tmp.path().join("aside/in/state"), "").unwrap();
        let told = news(&mut watch, &mut now);
        assert_eq!(told, names.map(PathBuf::from).into(), "{later}");
        assert!(watch.native.as_ref().unwrap().astray().is_empty());
    }
}

#[test]
fn a_link_that_became_a_folder_is_one_of_the_tree() {
    let tmp = tree();
    let (root, far) = (tmp.path().join("work"), tmp.path().join("far"));
    let real = root.join("node_modules");
    for dir in [&root, &far] {
        fs::create_dir(dir).unwrap();
    }
    symlink(&far, &real).unwrap();
    // Git does not ignore it here, so each file in it is news.
    let mut watch = start(&root, spec(&[], &["node_modules/in"]));
    fs::remove_file(&real).unwrap();
    fs::create_dir(&real).unwrap();
    watch.entries(); // reads all events
    let names = ["node_modules/in", "other"];
    watch.update(spec(&[], &names)).unwrap();
    assert!(watch.drain(0).unwrap().reconcile);
    for name in ["in", "file"] {
        fs::write(real.join(name), "").unwrap();
        fs::write(far.join(name), "").unwrap();
    }
    let told = ["node_modules/file", "node_modules/in"].map(PathBuf::from);
    assert_eq!(news(&mut watch, &mut 0), told.into());
}

/// Small trees of all that the rules treat apart. The watch that got more names
/// has the same folders as one that starts with them, now and after edits. So
/// it has after edits that it lived through, also in what a link leads to.
#[test]
fn a_watch_that_grew_is_the_one_that_starts_with_all_names() {
    const PARTS: [&str; 5] = ["a", "b", "out", "node_modules", "nest"];
    let mut seed = 0x9E37_79B9_7F4A_7C15_u64;
    let mut next = move |most: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed >> 20) as usize % most
    };
    fn name(next: &mut impl FnMut(usize) -> usize, deep: usize) -> String {
        let parts = (0..=next(deep)).map(|_| PARTS[next(5)]);
        parts.collect::<Vec<_>>().join("/")
    }
    let (mut grown, mut own) = (0, 0);
    for round in 0..600 {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("work");
        let far = tmp.path().join("far");
        for dir in ["a", "a/b", "b/a", "out/a"] {
            fs::create_dir_all(root.join(dir)).unwrap();
            fs::create_dir_all(far.join(dir)).unwrap();
        }
        let change = |kind: usize, path: &Path| {
            let _ = fs::create_dir_all(path.parent().unwrap());
            // Any of them may fail: then the tree is another one.
            let _ = match kind {
                0 => fs::write(path, "x"),
                1 => symlink(&far, path),
                2 => fs::create_dir_all(path.join(".git")),
                3 => fs::remove_dir_all(path),
                4 => fs::remove_file(path),
                _ => fs::create_dir_all(path),
            };
        };
        let steps: Vec<_> = (0..24).map(|n| (n % 8, name(&mut next, 4))).collect();
        let inputs: Vec<_> = (0..6).map(|_| name(&mut next, 4)).collect();
        let excluded = [
            name(&mut next, 2),
            name(&mut next, 3),
            "node_modules".into(),
        ];
        for (kind, path) in &steps[..16] {
            change(*kind, &root.join(path));
        }
        let of = |names: &[String]| {
            let excluded: Vec<_> = excluded.iter().map(String::as_str).collect();
            spec(
                &excluded,
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
            )
        };
        let mut watch = start(&root, of(&inputs[..3]));
        let between: Vec<_> = (0..next(5))
            .map(|_| (next(9), next(2) == 0, name(&mut next, 3)))
            .collect();
        for (kind, beyond, path) in &between {
            let path = if *beyond { &far } else { &root }.join(path);
            match kind {
                // No event tells of these if it is behind a link.
                8 => {
                    let _ = fs::rename(&far, tmp.path().join("aside"));
                    let _ = fs::create_dir_all(far.join("node_modules/a"));
                    let _ = fs::create_dir_all(far.join("b"));
                }
                _ => change(*kind, &path),
            }
            if next(2) == 0 {
                watch.entries(); // reads all events
            }
        }
        // As before an update: all that was told is followed.
        watch.entries();
        left(0, 1_000);
        watch.update(of(&inputs)).unwrap();
        if watch.limit().is_some() {
            continue; // more names than folders
        }
        grown += 1;
        own += usize::from(folders_left() < 1_000);
        let mut whole = start(&root, of(&inputs));
        let told = |watch: &Watch| watch.native.as_ref().unwrap().told();
        assert_eq!(
            told(&watch),
            told(&whole),
            "{round} {steps:?} {between:?} {inputs:?} {excluded:?}"
        );
        let astray = watch.native.as_ref().unwrap().astray();
        assert_eq!(
            astray,
            [] as [PathBuf; 0],
            "{round} {steps:?} {between:?} {inputs:?}"
        );
        for (kind, path) in &steps[16..] {
            change(*kind, &root.join(path));
            let mut both = [&mut watch, &mut whole].map(|w| {
                w.request_reconcile();
                let batch = w.drain(0).unwrap();
                (batch.paths, batch.lost.is_some(), told(w))
            });
            both[0].2[4].clear(); // where links once led may differ
            both[1].2[4].clear();
            assert_eq!(
                both[0], both[1],
                "{round} {kind} {path} {steps:?} {inputs:?} {excluded:?}"
            );
        }
    }
    assert!(grown > 200 && own > 60, "{grown} {own}");
}

/// 032-1394. More names wait in the kernel's queue than one batch holds. They go
/// out in parts, and none of them is a loss, which would cost a look at the whole
/// tree.
#[test]
fn names_that_one_batch_cannot_hold_go_out_in_several() {
    let tmp = tree();
    let root = tmp.path();
    let mut watch = start(root, spec(&["out"], &[]));
    for n in 0..6_000 {
        symlink("nowhere", root.join(format!("d0/{n}"))).unwrap();
    }
    let mut told = BTreeSet::new();
    for now in 1..=300 {
        if let Some(batch) = watch.drain(now) {
            assert!(batch.lost.is_none(), "at {now} ms");
            told.extend(batch.paths);
        }
    }
    assert_eq!(told.iter().filter(|p| p.starts_with("d0/")).count(), 6_000);
}
