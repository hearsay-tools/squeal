//! 032-1013. Of which names can the watch say that they never came? The kernel
//! is real, and nothing here sleeps: an event is there when the call returns.
#![cfg(target_os = "linux")]
use squeal_watch::{Watch, WatchSpec};
use std::collections::BTreeSet;
use std::fs::{self, File};
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

/// `box` is ignored, `src` is not. Both hold `old`.
fn tree() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("work");
    for dir in ["box", "src"] {
        fs::create_dir_all(root.join(dir)).unwrap();
        fs::write(root.join(dir).join("old"), "").unwrap();
    }
    (tmp, root)
}
fn excluding(names: &[&str]) -> WatchSpec {
    WatchSpec {
        excluded: names.iter().map(PathBuf::from).collect(),
        ..WatchSpec::default()
    }
}
fn start(root: &Path) -> Watch {
    let mut watch = Watch::start(root, excluding(&["box"]), 0).unwrap();
    assert!(watch.drain(0).unwrap().reconcile);
    watch
}
/// As a launch does it.
fn note(watch: &mut Watch, root: &Path) -> u64 {
    watch.note(
        Path::new("box"),
        &File::open(root.join("box")).unwrap().into(),
    );
    watch.mark()
}
fn never(watch: &mut Watch, mark: u64, names: &[&str]) -> BTreeSet<String> {
    let asked = names.iter().map(|n| (PathBuf::from(n), mark));
    let never = watch.never(asked).into_iter();
    never.map(|p| p.to_str().unwrap().to_owned()).collect()
}
fn flash(file: PathBuf) {
    fs::write(&file, "").unwrap();
    fs::remove_file(file).unwrap();
}

#[test]
fn only_a_name_that_did_not_come_in_any_way_never_came() {
    let (tmp, root) = tree();
    let mut watch = start(&root);
    flash(root.join("box/before"));
    let mark = note(&mut watch, &root);
    for dir in ["box", "src"] {
        let at = |name: &str| root.join(dir).join(name);
        flash(at("file"));
        fs::create_dir(at("folder")).unwrap();
        fs::remove_dir(at("folder")).unwrap();
        let ways: [(&str, &dyn Fn(PathBuf)); 4] = [
            ("link", &|to| symlink("old", to).unwrap()),
            ("hard", &|to| fs::hard_link(at("old"), to).unwrap()),
            ("renamed", &|to| fs::rename(at("old"), to).unwrap()),
            ("moved", &|to| {
                fs::write(tmp.path().join("out"), "").unwrap();
                fs::rename(tmp.path().join("out"), to).unwrap();
            }),
        ];
        for (name, way) in ways {
            way(at(name));
            fs::remove_file(at(name)).unwrap();
            fs::write(at("old"), "").unwrap();
        }
        flash(at("Cased.JSON"));
    }
    let names = [
        "file",
        "folder",
        "link",
        "hard",
        "renamed",
        "moved",
        "cased.json",
        "not",
        "before",
    ];
    let of = |dir: &str| names.map(|name| format!("{dir}/{name}"));
    let names: Vec<_> = [of("box"), of("src")].concat();
    let names: Vec<_> = names.iter().map(String::as_str).collect();
    let told = never(&mut watch, mark, &names);
    let told: Vec<_> = told.iter().map(String::as_str).collect();
    assert_eq!(told, ["box/before", "box/not", "src/before", "src/not"]);
    // Of a later run, all of them, also when the old names are forgotten.
    let mark = note(&mut watch, &root);
    watch.forget(mark);
    assert_eq!(never(&mut watch, mark, &names).len(), names.len());
    flash(root.join("box/not"));
    assert_eq!(never(&mut watch, mark, &names).len(), names.len() - 1);
}

#[test]
fn a_folder_that_was_not_watched_all_the_time_says_nothing() {
    let (tmp, root) = tree();
    let names = ["box/not", "src/not", "gone/not"];
    let mut watch = start(&root);
    let early = watch.mark();
    assert_eq!(never(&mut watch, early, &names), ["src/not".into()].into());
    let mark = note(&mut watch, &root);
    assert_eq!(never(&mut watch, early, &names), ["src/not".into()].into());
    assert_eq!(never(&mut watch, mark, &names).len(), 2);

    // Another folder stands in its place for a while, and nobody looks.
    for dir in ["box", "src"] {
        let mark = note(&mut watch, &root);
        assert_eq!(never(&mut watch, mark, &names).len(), 2);
        let (here, away, new) = (root.join(dir), tmp.path().join("a"), tmp.path().join("n"));
        fs::create_dir(&new).unwrap();
        fs::write(new.join("not"), "").unwrap();
        fs::rename(&here, &away).unwrap();
        fs::rename(&new, &here).unwrap();
        fs::rename(&here, &new).unwrap();
        fs::rename(&away, &here).unwrap();
        fs::remove_dir_all(&new).unwrap();
        let left = never(&mut watch, mark, &names);
        assert!(!left.contains(&format!("{dir}/not")), "{left:?}");
        assert_eq!(left.len(), 1);
    }
    // It goes and comes with the same name.
    let mark = note(&mut watch, &root);
    fs::remove_dir_all(root.join("box")).unwrap();
    fs::create_dir(root.join("box")).unwrap();
    assert_eq!(never(&mut watch, mark, &names), ["src/not".into()].into());
    let mark = note(&mut watch, &root);
    assert_eq!(never(&mut watch, mark, &names).len(), 2);
    // A link to a folder outside is no such folder.
    fs::rename(root.join("box"), tmp.path().join("out")).unwrap();
    symlink(tmp.path().join("out"), root.join("box")).unwrap();
    assert_eq!(never(&mut watch, mark, &names), ["src/not".into()].into());
}

#[test]
fn new_rules_leave_no_gap() {
    let (_tmp, root) = tree();
    let mut watch = start(&root);
    let mark = note(&mut watch, &root);
    let names = [
        "box/one", "box/two", "box/not", "src/one", "src/two", "src/not",
    ];
    flash(root.join("box/one"));
    flash(root.join("src/one"));
    // `src` is ignored from now on, and later `box` no more.
    watch.update(excluding(&["box", "src"])).unwrap();
    assert_eq!(never(&mut watch, mark, &names).len(), 4);
    watch.update(excluding(&["src"])).unwrap();
    flash(root.join("box/two"));
    flash(root.join("src/two"));
    watch.update(excluding(&["box"])).unwrap();
    let left = never(&mut watch, mark, &names);
    assert_eq!(left, ["box/not".into(), "src/not".into()].into());
}

#[test]
fn a_lost_event_ends_all_that_was_known() {
    let (_tmp, root) = tree();
    let most = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap();
    let most: usize = most.trim().parse().unwrap();
    let mut watch = start(&root);
    let mark = note(&mut watch, &root);
    for n in 0..most + 100 {
        flash(root.join(["box/a", "box/b"][n % 2]));
    }
    flash(root.join("box/late"));
    let names = ["box/late", "box/not", "src/not"];
    assert_eq!(never(&mut watch, mark, &names).len(), 0);
    // A new watch, as after each loss.
    assert!(watch.drain(100).unwrap().lost.is_some() && watch.needs_rearm());
    watch.update(excluding(&["box"])).unwrap();
    assert_eq!(never(&mut watch, mark, &names).len(), 0);
    let mark = note(&mut watch, &root);
    assert_eq!(never(&mut watch, mark, &names).len(), 3);
}

/// Some disks take these for one name: ext4 with `casefold`, ZFS with a
/// normal form. The event has the one spelling, and the question the other.
#[test]
fn a_name_that_a_disk_may_take_for_another_proves_nothing() {
    let (tmp, plain) = tree();
    // What stands above the project does not matter.
    let root = tmp.path().join("projet-\u{e9}t\u{e9}");
    fs::rename(plain, &root).unwrap();
    let mut watch = start(&root);
    for dir in ["box", "src"] {
        for (comes, asked) in [
            ("caf\u{e9}", "cafe\u{301}"),
            ("cafe\u{301}", "caf\u{e9}"),
            ("\u{17f}.json", "s.json"),
            ("s.json", "\u{17f}.json"),
            ("\u{212a}.json", "k.json"),
            ("k.json", "\u{212a}.json"),
        ] {
            let mark = note(&mut watch, &root);
            flash(root.join(dir).join(comes));
            let left = never(&mut watch, mark, &[&format!("{dir}/{asked}")]);
            assert!(left.is_empty(), "{comes:?} {asked:?}");
        }
        let mark = note(&mut watch, &root);
        flash(root.join(dir).join("other"));
        let not = format!("{dir}/not");
        assert_eq!(never(&mut watch, mark, &[&not]), [not].into());
    }
}
