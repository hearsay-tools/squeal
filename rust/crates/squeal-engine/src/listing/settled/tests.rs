//! A look for one file asks about the other folders and reads only those that
//! moved. Each time a look that reads everything says whether that was right.
use super::super::{
    Listing,
    views::{OBSERVATIONS, look},
};
use super::*;
use squeal_watch::{Batch, Loss, Watch};
use squeal_worktree::WorktreeEnv;
use std::{
    cell::Cell,
    fs,
    os::unix::fs::{PermissionsExt, symlink},
    path::PathBuf,
    process::Command,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

struct Tree {
    dir: PathBuf,
    ledger: Ledger,
    listing: Listing,
    watch: Watch,
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).unwrap();
    }
}

const FOLDERS: [&str; 9] = [
    "a", "a/b", "a/b/c", "a/b/c/d", "a/x", "out", "out/in", "e", "e/f",
];
/// Listed alone. The last four are folders only now and then, or never.
const NAMED: [&str; 9] = [
    "a/", "out/", "e/", "e/f/", "a/b/", "gone/", "gone/in/", "e/file/", "e/later/",
];

impl Tree {
    /// `a` and `out`, which git ignores, are followed down, the others named.
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().canonicalize().unwrap();
        let dir = dir.join(format!("squeal-settled-{name}-{}", std::process::id()));
        let root = dir.join("repo");
        for folder in FOLDERS {
            fs::create_dir_all(root.join(folder)).unwrap();
            fs::write(root.join(folder).join("file"), "x").unwrap();
        }
        fs::write(root.join(".gitignore"), "out/\n").unwrap();
        let git = Command::new("/usr/bin/git")
            .args(["init", "-q"])
            .arg(&root)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status();
        assert!(git.unwrap().success());
        let env = WorktreeEnv::new(
            root.clone(),
            dir.clone(),
            dir.clone(),
            "/usr/bin/git".into(),
            None,
            [("GIT_CONFIG_NOSYSTEM".into(), "1".into())].into(),
        );
        let mut ledger = Ledger::default();
        let mut listing = Listing::new(&env.unwrap(), Duration::from_secs(20)).unwrap();
        for top in ["a", "out"] {
            let top = ledger.intern(top.as_bytes()).unwrap();
            listing.follow(Some(top));
        }
        for name in NAMED {
            listing.name(&mut ledger, name).unwrap();
        }
        let spec = listing.watch_spec(&ledger).unwrap();
        let watch = Watch::start(&root, spec, 0).unwrap();
        let mut tree = Self {
            dir,
            ledger,
            listing,
            watch,
        };
        tree.look(None, None);
        tree.look(None, None);
        tree
    }
    fn at(&self, name: &str) -> PathBuf {
        self.dir.join("repo").join(name)
    }
    /// The paths that moved, and how many folders were read for it.
    fn look(&mut self, hint: Option<&str>, lost: Option<Loss>) -> (Vec<String>, usize) {
        // A change is never in the tick of the look before. Apart from that the
        // clock of the looks says that all of it was long ago.
        std::thread::sleep(Duration::from_millis(12));
        let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
        let batch = Batch {
            paths: hint.into_iter().map(PathBuf::from).collect(),
            reconcile: hint.is_none(),
            lost,
        };
        let before = OBSERVATIONS.get();
        let at = now.as_millis() as i64 + 10_000;
        let (ledger, watch) = (&mut self.ledger, &mut self.watch);
        let pass = self.listing.stage(ledger, watch, &batch, 1, at).unwrap();
        let moved = pass.moved().to_vec();
        self.listing.accept(ledger, pass).unwrap();
        (moved, OBSERVATIONS.get() - before)
    }
    fn narrow(&mut self) -> (Vec<String>, usize) {
        self.look(Some("a/x/file"), None)
    }
    /// Nothing may be known that reading every folder again does not say too.
    fn check(&mut self, what: &str) {
        let before = (self.listing.views.clone(), self.listing.trees.clone());
        // It can name a folder whose files changed, since no hint told of them.
        let read = self.look(None, Some(Loss::Dropped)).1;
        for (dir, now) in &self.listing.views {
            let name = bare(&self.ledger, *dir).unwrap();
            let same = before.0.get(dir) == Some(now);
            assert!(same, "{name:?} missed after {what}");
        }
        assert_eq!(before.0.len(), self.listing.views.len(), "{what}");
        assert!(before.1 == self.listing.trees, "{what}");
        assert!(read > NAMED.len(), "{read} read");
    }
    fn trusts(&self) -> bool {
        Root::open(&self.at("")).unwrap().trusts_times()
    }
}

#[test]
fn a_look_for_one_file_reads_only_the_folders_that_moved() {
    let mut tree = Tree::new("few");
    if !tree.trusts() {
        return;
    }
    // Also while somebody writes all the time.
    for (moving, new) in [(false, "out/in/new"), (true, "out/in/more")] {
        tree.listing.set_moving(moving);
        assert_eq!(tree.narrow(), (vec![], 0));
        fs::write(tree.at(new), "").unwrap();
        assert_eq!(tree.narrow(), (vec!["out/in/".into()], 1));
    }
    tree.listing.set_moving(false);
    fs::create_dir(tree.at("a/b/c/new")).unwrap();
    // A folder that no look has read yet is no change of its own.
    assert_eq!(tree.narrow(), (vec!["a/".into(), "a/b/c/".into()], 2));
    fs::write(tree.at("a/b/c/new/file"), "").unwrap();
    assert_eq!(tree.narrow(), (vec!["a/b/c/new/".into()], 1));
    fs::create_dir_all(tree.at("gone/in")).unwrap();
    assert_eq!(tree.narrow(), (vec!["gone/".into(), "gone/in/".into()], 2));
    tree.check("all of it");
}

type Change = (&'static str, fn(&Tree));
#[test]
fn whatever_happens_to_a_folder_a_look_for_another_file_sees_it() {
    let changes: [Change; 14] = [
        ("a folder moves away", |t| {
            fs::rename(t.at("a/b"), t.at("aside")).unwrap()
        }),
        ("and back", |t| {
            fs::rename(t.at("aside"), t.at("a/b")).unwrap()
        }),
        ("another folder with the same names", |t| {
            fs::rename(t.at("e"), t.at("aside")).unwrap();
            fs::create_dir_all(t.at("e/f")).unwrap();
            fs::write(t.at("e/file"), "").unwrap();
            fs::write(t.at("e/f/file"), "").unwrap();
        }),
        ("a link to the folder", |t| {
            fs::rename(t.at("out/in"), t.at("out/old")).unwrap();
            symlink("old", t.at("out/in")).unwrap();
        }),
        ("a link above it", |t| {
            fs::rename(t.at("a/b"), t.at("b")).unwrap();
            symlink("../b", t.at("a/b")).unwrap();
        }),
        ("the folder itself again", |t| {
            fs::remove_file(t.at("a/b")).unwrap();
            fs::rename(t.at("b"), t.at("a/b")).unwrap();
        }),
        ("a repository begins above it", |t| {
            fs::create_dir(t.at("a/.git")).unwrap()
        }),
        ("the repository ends", |t| {
            fs::remove_dir(t.at("a/.git")).unwrap()
        }),
        ("a file becomes a folder", |t| {
            fs::remove_file(t.at("e/file")).unwrap();
            fs::create_dir(t.at("e/file")).unwrap();
        }),
        ("a folder that may not be read", |t| {
            fs::set_permissions(t.at("e/f"), fs::Permissions::from_mode(0o000)).unwrap()
        }),
        ("and may again", |t| {
            fs::set_permissions(t.at("e/f"), fs::Permissions::from_mode(0o755)).unwrap()
        }),
        ("a missing one comes", |t| {
            fs::create_dir(t.at("gone")).unwrap()
        }),
        ("a file in its place", |t| {
            fs::remove_dir(t.at("gone")).unwrap();
            fs::write(t.at("gone"), "").unwrap();
        }),
        ("and it goes", |t| fs::remove_file(t.at("gone")).unwrap()),
    ];
    let mut tree = Tree::new("all");
    for (what, change) in changes {
        change(&tree);
        let (moved, _) = tree.narrow();
        assert!(!moved.is_empty(), "{what}");
        tree.check(what);
        assert_eq!(tree.narrow().0, [""; 0], "{what}");
    }
}

#[test]
fn random_changes_are_all_seen() {
    let mut tree = Tree::new("random");
    let mut seed = 1385u64;
    let mut next = move |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % below
    };
    let names = ["", "file", "new", "in", "f", "d", ".git", "later"];
    let (mut reads, mut looks, mut folders) = ([0; 2], [0; 2], 0);
    for _ in 0..150 {
        // Somebody writes all the time, so a look does without its last check.
        let moving = next(3) == 0;
        let mut did = vec![];
        for _ in 0..=next(3) {
            let mut name = || {
                let folder = FOLDERS.into_iter().chain(["gone"]).nth(next(10)).unwrap();
                PathBuf::from(folder).join(names[next(names.len())])
            };
            let (one, two) = (name(), name());
            let (from, to) = (
                tree.at(one.to_str().unwrap()),
                tree.at(two.to_str().unwrap()),
            );
            let kind = next(7);
            // Most of these cannot be done where they fall.
            let done = match kind {
                0 => fs::write(&from, "x"),
                1 => fs::create_dir_all(&from),
                2 => fs::remove_file(&from),
                3 => fs::remove_dir(&from),
                4 => fs::rename(&from, &to),
                5 => symlink(&to, &from),
                _ => fs::remove_file(&from).and_then(|()| fs::create_dir(&from)),
            };
            did.push((kind, one, two, done.is_ok()));
        }
        tree.listing.set_moving(moving);
        reads[usize::from(moving)] += tree.narrow().1;
        looks[usize::from(moving)] += 1;
        tree.listing.set_moving(false);
        tree.check(&format!("{did:?}"));
        folders += tree.listing.views.len();
    }
    // The names are few, so most changes meet, and a repository above a folder
    // stays for long: it is read each time.
    let (all, some) = (reads[0] + reads[1], looks[0] > 30 && looks[1] > 30);
    assert!(!tree.trusts() || some && all * 3 < folders * 2, "{reads:?}");
}

type Swap = (&'static str, fn(&Path));
/// Between two questions of one visit. What was asked on that way counts for
/// nothing, and the folders beside it are not read for it.
#[test]
fn a_folder_that_is_swapped_while_it_is_asked_about_is_not_taken_as_known() {
    let changes: [Swap; 3] = [
        ("another one", |a| {
            fs::rename(a, a.with_file_name("aside")).unwrap();
            fs::create_dir_all(a.join("b/c")).unwrap();
        }),
        ("a link to where it is now", |a| {
            fs::rename(a, a.with_file_name("aside")).unwrap();
            symlink("aside", a).unwrap();
        }),
        ("a repository", |a| fs::create_dir(a.join(".git")).unwrap()),
    ];
    for (what, change) in changes {
        // With another folder to ask about after those in `a`, and without.
        for (after, more) in ["a", "a/b/c", "a/b/c/d"]
            .map(|after| [(after, true), (after, false)])
            .as_flattened()
        {
            let tree = Tree::new("during");
            if !tree.trusts() {
                return;
            }
            let root = Root::open(&tree.at("")).unwrap();
            let (views, ledger) = (&tree.listing.views, &tree.ledger);
            let name = |dir| path(bare(ledger, dir).unwrap().as_bytes());
            let mut dirs: Vec<Known> = (views.iter())
                .map(|(&dir, read)| (name(dir), dir, read.as_ref().unwrap()))
                .collect();
            dirs.retain(|(name, ..)| *more || name.starts_with("a"));
            dirs.sort_unstable_by_key(|known| known.0);
            let later = i64::MAX / 2;
            let all = ask(&root, &dirs, later, &|_| ());
            assert_eq!(all.len(), dirs.len());
            let once = Cell::new(Some(change));
            let same = ask(&root, &dirs, later, &|name| {
                if name == Path::new(after)
                    && let Some(change) = once.take()
                {
                    change(&tree.at("a"));
                }
            });
            assert!(once.take().is_none());
            for &dir in &same {
                let now = look(&root, bare(ledger, dir).unwrap()).unwrap().0;
                let known = views[&dir].as_ref() == Some(&now);
                assert!(known, "{:?}: {what} after {after}", name(dir));
            }
            let beside = (dirs.iter()).filter(|(name, ..)| !name.starts_with("a"));
            let beside: Vec<_> = beside.filter(|(_, dir, _)| same.contains(dir)).collect();
            assert!(beside.len() > 5 || !more, "{what} after {after}");
        }
    }
}

/// Which files a look with few hints is about, as the walk up from each says.
#[test]
fn a_hint_is_about_its_own_name_and_all_that_is_in_it() {
    let names = ["a", "a/b", "a/b/c", "ab", "a-/b", "b/a", "a/bc"];
    for hint in ["", "a", "a/b", "b", "a/b/c/d"] {
        for name in names {
            let up = Path::new(name)
                .ancestors()
                .any(|dir| dir == Path::new(hint));
            let found = super::super::is_in(name.as_bytes(), hint.as_bytes());
            assert_eq!(found, up, "{name} in {hint:?}");
        }
    }
}
