use super::*;
use crate::listing::inspect::verify;
use crate::{
    listing::{
        inspect::{Entry, Walk},
        split::Threads,
    },
    revision::OPENS,
};
use rustix::fs::fstat;
use std::{collections::BTreeSet, fs, os::unix::fs::symlink, time::Duration};

const FOLDERS: [&str; 7] = [
    "a",
    "a/b",
    "a/b/c",
    "a/b/c/d",
    "a/b/e",
    "a-b",
    "z/y/x/w/v/u/t/s/r/q/p/o/n/m/l/k/j/i/h",
];

struct Tree(PathBuf);
impl Tree {
    fn new(name: &str) -> Self {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        let dir = tmp.join(format!("squeal-again-{name}-{}", std::process::id()));
        for folder in FOLDERS {
            fs::create_dir_all(dir.join(folder)).unwrap();
            fs::write(dir.join(folder).join("file"), folder).unwrap();
        }
        // A folder that changes right after it was made could keep its times.
        std::thread::sleep(Duration::from_millis(20));
        Self(dir)
    }
    fn walked(&self) -> (Root, Walk) {
        let root = Root::open(&self.0).unwrap();
        let mut walk = Walk::default();
        for folder in FOLDERS {
            let entry = walk.inspect(&root, &Path::new(folder).join("file"));
            assert!(matches!(entry, Ok(Entry::File(..))));
        }
        (root, walk)
    }
    fn aside(&self) -> PathBuf {
        self.0.with_extension("aside")
    }
    /// Every folder on every way, in path order.
    fn folders(&self) -> Vec<(PathBuf, Stat)> {
        let all = FOLDERS.iter().flat_map(|f| Path::new(f).ancestors());
        let all: BTreeSet<_> = all.filter(|f| !f.as_os_str().is_empty()).collect();
        let stat = |f: &&Path| fstat(fs::File::open(self.0.join(f)).unwrap()).unwrap();
        all.iter().map(|f| (f.to_path_buf(), stat(f))).collect()
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
        let aside = self.aside();
        let _ = fs::remove_file(&aside).or_else(|_| fs::remove_dir_all(&aside));
    }
}

/// 032-1285: each folder was opened again from the root, step by step: for
/// 7,000 folders a fifth of the engine's time in a look.
#[test]
fn the_second_look_opens_each_folder_once() {
    let tree = Tree::new("once");
    let (root, walk) = tree.walked();
    let before = OPENS.get();
    walk.verify(Threads::new(1), &root).unwrap();
    // Six, and fifteen of the deep one. The four below those are not kept open:
    // one, two, three and four steps from the last that is.
    assert_eq!(OPENS.get() - before, 31);
}

/// As it was before: each folder from the root, and nothing kept.
fn one_by_one(root: &Root, folders: &[(PathBuf, Stat)]) -> io::Result<()> {
    folders.iter().try_for_each(|(path, before)| {
        let Entry::Directory(fd) = root.inspect(path)? else {
            return Err(moved());
        };
        verify(before, fstat(fd))
    })
}

/// At the folder, and a free place beside the tree.
type Change = (&'static str, fn(&Path, &Path));
const CHANGES: [Change; 7] = [
    ("gone", |at, aside| fs::rename(at, aside).unwrap()),
    ("another one with the same content", swap),
    ("a link to where it is now", |at, aside| {
        fs::rename(at, aside).unwrap();
        symlink(aside, at).unwrap();
    }),
    ("a file in its place", |at, aside| {
        fs::rename(at, aside).unwrap();
        fs::write(at, "").unwrap();
    }),
    ("one more file", |at, _| {
        fs::write(at.join("new"), "").unwrap()
    }),
    ("a repository of its own", |at, _| {
        fs::create_dir(at.join(".git")).unwrap()
    }),
    ("away and back", |at, aside| {
        fs::rename(at, aside).unwrap();
        fs::rename(aside, at).unwrap();
    }),
];
fn swap(at: &Path, aside: &Path) {
    fs::rename(at, aside).unwrap();
    fs::create_dir(at).unwrap();
    for entry in fs::read_dir(aside).unwrap() {
        let name = entry.unwrap().file_name();
        fs::rename(aside.join(&name), at.join(&name)).unwrap();
    }
}

#[test]
fn a_folder_that_changes_between_the_two_looks_is_noticed() {
    for n in [0, 1, 2, 3, 4, 5, 6, 20, 21, 24] {
        for (what, change) in CHANGES {
            let tree = Tree::new("noticed");
            let (root, folders) = (Root::open(&tree.0).unwrap(), tree.folders());
            verify_all(&root, false, &folders).unwrap();
            change(&tree.0.join(&folders[n].0), &tree.aside());
            // Also where a thread begins in the middle.
            for from in 0..folders.len() {
                let part = &folders[from..];
                let before = one_by_one(&root, part).map_err(|e| e.kind());
                let now = verify_all(&root, false, part).map_err(|e| e.kind());
                assert_eq!(now, before, "{what}: {:?} from {from}", folders[n].0);
                assert!(from > n || now.is_err(), "{what}: {:?}", folders[n].0);
            }
        }
    }
}

/// The folders below are reached through the open one. The way by name leads
/// to another folder then.
#[test]
fn a_folder_that_is_swapped_during_the_second_look_is_noticed() {
    for (swapped, rule) in (0..3).flat_map(|n| [(n, Nested::Boundary), (n, Nested::Told)]) {
        let tree = Tree::new("during");
        let (root, folders) = (Root::open(&tree.0).unwrap(), tree.folders());
        let [a, b, c, d, ..] = &folders[..] else {
            panic!()
        };
        assert_eq!(d.0, Path::new("a/b/c/d"));
        let mut again = Way::new(&root, rule);
        for (path, before) in [a, b, c] {
            again.folder(path, before).unwrap();
        }
        swap(&tree.0.join(&folders[swapped].0), &tree.aside());
        let rest = again.folder(&d.0, &d.1).and_then(|()| again.leave(0));
        assert_eq!(rest.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }
}

/// `a` and `a/b` are compared, then comes `change`, and the walk goes back up.
/// The times of `a` tell nothing: a file system may count in whole seconds, or
/// in ticks of a few milliseconds.
fn changed_at_the_end(dir: &Path, rule: Nested, change: impl FnOnce(&Path)) -> io::Result<()> {
    let root = Root::open(dir).unwrap();
    let folders = ["a", "a/b"].map(PathBuf::from).map(|at| {
        let stat = fstat(fs::File::open(dir.join(&at)).unwrap()).unwrap();
        (at, stat)
    });
    let mut again = Way::new(&root, rule);
    for (path, before) in &folders {
        again.folder(path, before).unwrap();
    }
    change(&dir.join("a"));
    again.way[0].stat = fstat(&again.way[0].fd).unwrap();
    again.leave(0)
}

#[test]
fn a_change_that_the_times_do_not_tell_is_noticed_on_the_way_back() {
    let changes: [Change; 3] = [
        ("another one", |a, aside| {
            fs::rename(a, aside).unwrap();
            fs::create_dir(a).unwrap();
        }),
        ("a link to where it is now", CHANGES[2].1),
        ("a repository of its own", CHANGES[5].1),
    ];
    for (what, change) in changes {
        for rule in [Nested::Boundary, Nested::Told] {
            let tree = Tree::new("times");
            let end = changed_at_the_end(&tree.0, rule, |a| change(a, &tree.aside()));
            let kind = end.map_err(|e| e.kind());
            assert_eq!(kind, Err(io::ErrorKind::WouldBlock), "{what}");
        }
    }
}

/// Where a repository is no boundary, one that ends is a change too.
#[test]
fn a_repository_that_ends_is_noticed_on_the_way_back() {
    let tree = Tree::new("ends");
    fs::create_dir(tree.0.join("a/.git")).unwrap();
    let end = changed_at_the_end(&tree.0, Nested::Told, |a| {
        fs::remove_dir(a.join(".git")).unwrap();
    });
    assert_eq!(end.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    fs::create_dir(tree.0.join("a/.git")).unwrap();
    changed_at_the_end(&tree.0, Nested::Told, |_| ()).unwrap();
}

/// What is mounted over a folder changes nothing at the folder. A mount needs
/// a user namespace, so the test runs again in one.
#[test]
#[cfg(target_os = "linux")]
fn a_folder_that_is_mounted_over_is_noticed_by_its_name() {
    use std::process::Command;
    const OWN: &str = "SQUEAL_TEST_OWN_MOUNTS";
    if std::env::var_os(OWN).is_none() {
        let inside = |args: &[&str]| {
            let mut cmd = Command::new("unshare");
            cmd.args(["--user", "--map-root-user", "--mount"]);
            cmd.args(args).env(OWN, "1").output()
        };
        if !inside(&["true"]).is_ok_and(|out| out.status.success()) {
            eprintln!("not tested: this host allows no user namespace");
            return;
        }
        let exe = std::env::current_exe().unwrap();
        let name = "listing::again::tests::a_folder_that_is_mounted_over_is_noticed_by_its_name";
        let out = inside(&[exe.to_str().unwrap(), "--exact", name]).unwrap();
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success() && said.contains("1 passed"), "{said}");
        return;
    }
    let tree = Tree::new("mounted");
    let run = |args: &[&Path]| {
        let done = Command::new(args[0]).args(&args[1..]).status().unwrap();
        assert!(done.success(), "{args:?}");
    };
    let (a, z) = (tree.0.join("a"), tree.0.join("z"));
    for rule in [Nested::Boundary, Nested::Told] {
        let end = changed_at_the_end(&tree.0, rule, |at| {
            run(&["mount".as_ref(), "--bind".as_ref(), &z, at]);
        });
        run(&["umount".as_ref(), &a]);
        assert_eq!(end.unwrap_err().kind(), io::ErrorKind::WouldBlock);
    }
}
