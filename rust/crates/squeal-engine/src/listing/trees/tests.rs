use super::*;
use crate::revision::OPENS;
use std::{fs, os::unix::fs::symlink, path::PathBuf, process::Command, time::Duration};

const DEEP: &str = "z/y/x/w/v/u/t/s/r/q/p/o/n/m/l/k/j/i";

struct Tree(PathBuf);
impl Tree {
    fn new(name: &str) -> Self {
        let tmp = std::env::temp_dir().canonicalize().unwrap();
        let dir = tmp.join(format!("squeal-there-{name}-{}", std::process::id()));
        for folder in ["a/b/c", "a/b/e", "a-b", "own/in/it", DEEP] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        fs::create_dir(dir.join("own/.git")).unwrap();
        fs::create_dir(dir.join(DEEP).join("h")).unwrap();
        fs::create_dir(dir.join(DEEP).join(".git")).unwrap();
        for file in ["a/file", "own/in/file"] {
            fs::write(dir.join(file), "").unwrap();
        }
        for (to, link) in [("a", "to-a"), ("nothing", "to-none"), ("../in", "own/in/l")] {
            symlink(to, dir.join(link)).unwrap();
        }
        let pipe = Command::new("mkfifo").arg(dir.join("a/pipe")).status();
        assert!(pipe.unwrap().success());
        let tree = Self(dir);
        tree.settle();
        tree
    }
    /// A folder that changed just now proves nothing.
    fn settle(&self) {
        std::thread::sleep(Duration::from_millis(70));
    }
    fn asked(&self) -> Option<Vec<There>> {
        there(&Root::open(&self.0).unwrap(), &names(), |_| ())
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

/// Not in path order, and one of them twice.
fn names() -> Vec<&'static Path> {
    let mut names = vec![
        "own/in/it",
        "a/b/e",
        "",
        "a",
        "a/b/c",
        "a-b",
        "a/b",
        "a",
        "own",
        "own/in",
        "own/none",
        "own/in/file",
        "own/in/l",
        "own/in/l/it",
        "own/.git",
        "own/.git/x",
        "a/file",
        "a/file/x",
        "a/pipe",
        "a/none",
        "none/x/y",
        "to-a",
        "to-a/b",
        "to-none",
        "z",
        "z/y/x",
    ];
    let deep = [DEEP, concat!("z/y/x/w/v/u/t/s/r/q/p/o/n/m/l/k/j/i", "/h")];
    names.extend(deep);
    names.extend([
        "z/y/x/w/v/u/t/s/r/q/p/o/n/m/l",
        "z/y/x/w/v/u/t/s/r/q/p/o/n/m/l/k/j",
    ]);
    names.into_iter().map(Path::new).collect()
}

/// As it was before 032-1306: each from the root, and nothing kept.
fn one_by_one(root: &Root, name: &Path) -> Option<There> {
    let mut entry = root.inspect(name).ok()?;
    let nested = matches!(entry, Entry::Outside);
    if nested {
        entry = root.inspect_nested(name).ok()?;
    }
    Some(match entry {
        Entry::Missing => There::Nothing,
        Entry::File(..) => There::File,
        Entry::Outside | Entry::Closed | Entry::Other => There::Other,
        Entry::Link(_) => There::Link(
            statat(&root.fd, name, AtFlags::empty())
                .is_ok_and(|s| FileType::from_raw_mode(s.st_mode).is_dir()),
        ),
        Entry::Directory(fd) => There::Folder(Times::settled(&fd)?, nested),
    })
}

type Change = (&'static str, fn(&Path));
const CHANGES: [Change; 9] = [
    ("nothing", |_| ()),
    ("a folder goes", |r| {
        fs::remove_dir(r.join("a/b/c")).unwrap()
    }),
    ("a file in its place", |r| {
        fs::write(r.join("a/b/c"), "").unwrap()
    }),
    ("a link in its place", |r| {
        fs::remove_file(r.join("a/b/c")).unwrap();
        symlink("../b", r.join("a/b/c")).unwrap();
    }),
    ("another folder of that name", |r| {
        fs::rename(r.join("a/b"), r.join("old")).unwrap();
        fs::create_dir_all(r.join("a/b/c")).unwrap();
    }),
    ("a repository begins", |r| {
        fs::create_dir(r.join("a/.git")).unwrap()
    }),
    ("a repository ends", |r| {
        fs::remove_dir(r.join("own/.git")).unwrap()
    }),
    ("a repository far down ends", |r| {
        fs::remove_dir(r.join(DEEP).join(".git")).unwrap();
    }),
    ("a file in a folder", |r| {
        fs::write(r.join("a-b/new"), "").unwrap()
    }),
];

#[test]
fn what_is_there_is_what_each_name_says_on_its_own() {
    let tree = Tree::new("same");
    let mut before = None;
    for (what, change) in CHANGES {
        change(&tree.0);
        tree.settle();
        let root = Root::open(&tree.0).unwrap();
        let alone = names().into_iter().map(|name| one_by_one(&root, name));
        let alone: Option<Vec<_>> = alone.collect();
        let now = tree.asked();
        assert!(now.is_some(), "{what}");
        assert!(now == alone, "{what}");
        assert!(now != before, "{what}");
        assert!(now == tree.asked(), "{what}");
        before = now;
    }
}

/// From the root each time, 7,231 folders of Squeal's own took 41,000 opens.
#[test]
fn each_listed_folder_is_opened_once() {
    let tree = Tree::new("once");
    let root = Root::open(&tree.0).unwrap();
    let names = [
        "a",
        "a/b",
        "a/b/c",
        "a/b/e",
        "a-b",
        "own",
        "own/in",
        "own/in/it",
    ];
    let before = OPENS.get();
    assert!(there(&root, &names.map(Path::new), |_| ()).is_some());
    assert_eq!(OPENS.get() - before, names.len());
}

#[test]
fn a_folder_that_changed_just_now_proves_nothing() {
    let tree = Tree::new("fresh");
    assert!(tree.asked().is_some());
    fs::write(tree.0.join("a/b/new"), "").unwrap();
    assert!(tree.asked().is_none());
}

/// What is below a folder is asked through the open one, so a change on the way
/// there may not be missed: the names after it are of the folder before.
#[test]
fn a_way_that_changes_while_it_is_asked_proves_nothing() {
    let changes: [Change; 4] = [
        ("another one", |a| {
            fs::rename(a, a.with_file_name("aside")).unwrap();
            fs::create_dir_all(a.join("b/c")).unwrap();
        }),
        ("a link to where it is now", |a| {
            fs::rename(a, a.with_file_name("aside")).unwrap();
            symlink("aside", a).unwrap();
        }),
        ("gone", |a| {
            fs::rename(a, a.with_file_name("aside")).unwrap()
        }),
        ("a repository", |a| fs::create_dir(a.join(".git")).unwrap()),
    ];
    for (what, change) in changes {
        // `z` comes after `a`, and nothing comes after `a/b/e`.
        for (after, names) in [
            ("a/b", &["a", "a/b", "a/b/c", "z"][..]),
            ("a/b/e", &["a/b/c", "a/b/e"]),
        ] {
            let tree = Tree::new("during");
            let root = Root::open(&tree.0).unwrap();
            let names: Vec<_> = names.iter().map(Path::new).collect();
            assert!(there(&root, &names, |_| ()).is_some());
            let found = there(&root, &names, |name| {
                if name == Path::new(after) {
                    change(&tree.0.join("a"));
                }
            });
            assert!(found.is_none(), "{what} after {after}");
        }
    }
}
