//! 032-1422. What git said of new and ignored names stands, or git is asked. A
//! debug build asks git each time as well and stops at a difference, so each
//! look here compares the two.
use super::names::{CHANGES, Change, Tree};
use super::*;
use std::os::unix::fs::symlink;
use std::sync::atomic::{AtomicUsize, Ordering};

fn pause() {
    std::thread::sleep(Duration::from_millis(70));
}

impl Tree {
    /// Whether a look at everything took the names from the one before it.
    fn stands(&mut self) -> bool {
        let before = self.listing.standing_looks.get();
        self.full();
        self.listing.standing_looks.get() > before
    }
    /// Until no time on the disk is too young to tell.
    fn old(&mut self) {
        pause();
        self.rest();
    }
}

/// These leave the names and the rules as they were. Git reads its default list
/// only if the settings name none.
const SAME: [&str; 4] = ["edit,", "atomic save", "closed and ignored", "default list"];

/// With these the disk does not tell enough, so git is asked each time.
const ODD: [&str; 10] = [
    "repository in a folder",
    "folder becomes a repository",
    "closed, ",
    "closed below",
    "closed and empty",
    "edit in git's own folder", // core.ignoreCase
    "sparse checkout",
    "submodule that is not there",
    "monitor",
    "git's own memory of folders",
];

fn outside(t: &Tree, text: &str) {
    fs::write(t.tmp.join("list"), text).unwrap();
}

const MORE: [(&str, Change); 17] = [
    // Both let a wrong pass through in 032-1220 part B.
    ("outside list emptied", |t| outside(t, "")),
    ("setting of this worktree", |t| {
        let set = ["config", "--worktree", "core.excludesFile", "/dev/null"];
        git(&t.root, &set);
    }),
    ("rules in an ignored folder", |t| {
        t.write("self/.gitignore", "build\n");
    }),
    ("rules with the same size and time", |t| {
        let file = t.root.join("db/.gitignore");
        let time = fs::metadata(&file).unwrap().modified().unwrap();
        fs::write(&file, "new\n").unwrap();
        fs::File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(time)
            .unwrap();
    }),
    ("file in an empty folder", |t| t.write("empty/file", "")),
    ("file in a new folder in an empty one", |t| {
        fs::create_dir_all(t.root.join("empty/a/b")).unwrap();
        t.write("empty/a/b/file", "");
    }),
    ("file for a folder", |t| {
        fs::remove_dir(t.root.join("empty")).unwrap();
        t.write("empty", "");
    }),
    ("link for a folder", |t| {
        fs::rename(t.root.join("src/deep"), t.tmp.join("deep")).unwrap();
        symlink(t.tmp.join("deep"), t.root.join("src/deep")).unwrap();
    }),
    ("link for a file", |t| {
        fs::remove_file(t.root.join("db/new")).unwrap();
        symlink("tracked", t.root.join("db/new")).unwrap();
    }),
    ("ignored file", |t| t.write("src/deep/x.log", "")),
    ("tracked file gone", |t| {
        fs::remove_file(t.root.join("src/a")).unwrap();
    }),
    ("skip-worktree", |t| {
        git(&t.root, &["update-index", "--skip-worktree", "src/a"]);
        fs::remove_file(t.root.join("src/a")).unwrap();
    }),
    ("sparse checkout", |t| {
        git(&t.root, &["sparse-checkout", "set", "src"]);
    }),
    ("submodule that is not there", |t| {
        let head = fs::read_to_string(t.tmp.join("head")).unwrap();
        let link = format!("160000,{},empty", head.trim());
        git(&t.root, &["update-index", "--add", "--cacheinfo", &link]);
    }),
    ("monitor", |t| {
        // It says that nothing changed since a token.
        let says = "printf 'token\\0'; :";
        git(&t.root, &["config", "core.fsmonitor", says]);
    }),
    ("git's own memory of folders", |t| {
        git(&t.root, &["config", "core.untrackedCache", "true"]);
    }),
    ("swapped folders", |t| {
        let at = |name: &str| t.root.join(name);
        fs::rename(at("empty"), at("other")).unwrap();
        fs::rename(at("db"), at("empty")).unwrap();
        fs::rename(at("other"), at("db")).unwrap();
    }),
];

fn tree(linked: bool) -> Tree {
    static COUNT: AtomicUsize = AtomicUsize::new(0);
    let n = COUNT.fetch_add(1, Ordering::Relaxed);
    let mut t = Tree::new(&format!("stands-{n}"), linked);
    fs::create_dir(t.root.join("self")).unwrap();
    t.write("self/.gitignore", "*\n");
    t.write("self/build", "");
    t.write("db/.gitignore", "nix\n");
    let mut head = Command::new("/usr/bin/git");
    let head = head.args(["rev-parse", "HEAD"]).current_dir(&t.root);
    fs::write(t.tmp.join("head"), head.output().unwrap().stdout).unwrap();
    outside(&t, "x.extra\n");
    t.write("src/x.extra", "");
    git(&t.root, &["config", "extensions.worktreeConfig", "true"]);
    let list = t.tmp.join("list");
    git(
        &t.root,
        &["config", "core.excludesFile", list.to_str().unwrap()],
    );
    t.old();
    t
}

/// Runs each case to its end, so that one that fails hides no other.
fn all(cases: impl Iterator<Item = (String, Box<dyn FnOnce()>)>) {
    let run = |(name, case): (String, Box<dyn FnOnce()>)| {
        let end = std::panic::catch_unwind(std::panic::AssertUnwindSafe(case));
        end.is_err().then_some(name)
    };
    let failed: Vec<_> = cases.filter_map(run).collect();
    assert!(failed.is_empty(), "{} failed: {failed:#?}", failed.len());
}

fn changes(linked: bool) {
    all(CHANGES.into_iter().chain(MORE).map(|(name, change)| {
        let case = format!("{name}, linked: {linked}");
        let run = move || {
            let mut t = tree(linked);
            assert!(t.stands(), "before");
            change(&t);
            let same = SAME.iter().any(|name| case.starts_with(name));
            assert_eq!(t.stands(), same, "{case}");
            // And later looks can take the names again, if nothing odd is there.
            t.old();
            let odd = ODD.iter().any(|name| case.starts_with(name));
            assert_eq!(t.stands(), !odd, "{case}: later");
        };
        (format!("{name}, linked: {linked}"), Box::new(run) as _)
    }));
}
#[test]
fn each_change_of_a_name_or_a_rule_has_git_asked() {
    changes(false);
}
#[test]
fn and_in_a_linked_worktree() {
    changes(true);
}

/// Git has read the folder, and its answer is not here yet. What comes then is in
/// the folder when it is read for later looks, and not in the answer.
#[test]
fn what_comes_while_git_answers_is_no_part_of_what_stands() {
    let whats = [
        ": > src/during",
        "rm db/new",
        "mkdir -p empty/y && : > empty/y/z",
        "mv db/new src/new",
        "echo new > db/.gitignore",
        "echo new > \"$HOME/list\"",
        "echo new > .git/info/exclude",
        "/usr/bin/git config core.excludesFile /dev/null",
        "/usr/bin/git add db/new",
        "/usr/bin/git init -q empty && : > empty/f",
    ];
    let cases = ["tracked", "status", "after"].map(|at| whats.map(|what| (at, what)));
    all(cases.into_iter().flatten().map(|(at, what)| {
        let run = move || {
            let mut t = tree(false);
            if at != "tracked" {
                // This look has to ask, and its answer is kept.
                t.write("src/other", "");
                pause();
            }
            let line = format!("cd '{}' && {{ {what}; }}\n", t.root.display());
            fs::write(t.tmp.join(at), line).unwrap();
            t.full();
            assert!(t.tmp.join("now").exists(), "git was not asked");
            // Each of these compares its names with git's.
            t.stands();
            t.old();
            t.stands();
        };
        (format!("{at}: {what}"), Box::new(run) as _)
    }));
}

/// Git saw it, and before the next look all is as it was before git's answer.
#[test]
fn what_only_git_saw_does_not_stand() {
    let whats = [
        (": > src/during", "rm src/during"),
        ("rm db/new", ": > db/new"),
        ("mkdir -p empty/y && : > empty/y/z", "rm -r empty/y"),
        ("mv db/new src/new", "mv src/new db/new"),
    ];
    all(whats.into_iter().map(|(what, back)| {
        let run = move || {
            let mut t = tree(false);
            t.write("src/other", "");
            pause();
            let line = format!("cd '{}' && {{ {what}; }}\n", t.root.display());
            fs::write(t.tmp.join("status"), line).unwrap();
            t.full();
            let mut sh = Command::new("sh");
            let sh = sh.args(["-c", back]).current_dir(&t.root);
            assert!(sh.status().unwrap().success());
            pause();
            t.stands();
            t.stands();
        };
        (what.to_owned(), Box::new(run) as _)
    }));
}

/// Changes one after the other, with no rest for the clock of the disk.
#[test]
fn a_change_in_the_same_moment_as_the_look_is_seen() {
    let mut t = tree(false);
    for n in 0..100 {
        t.write("src/one", "");
        if n % 2 == 0 {
            t.full();
        }
        fs::remove_file(t.root.join("src/one")).unwrap();
        t.write("src/two", "");
        t.full();
        fs::remove_file(t.root.join("src/two")).unwrap();
        if n % 3 == 0 {
            t.write("db/.gitignore", ["nix\n", "new\n"][n % 2]);
        }
        t.full();
    }
}

/// One that changed in the moment of the look may change once more and keep its
/// time, so nothing that it says is kept.
#[test]
fn what_is_too_young_to_tell_is_not_kept() {
    let whats: [(&str, Change); 5] = [
        ("folder", |t| t.write("src/young", "")),
        ("rules", |t| t.write("db/.gitignore", "nix\n")),
        ("outside list", |t| outside(t, "x.extra\n")),
        ("own list", |t| t.write(".git/info/exclude", "")),
        ("index", |t| {
            let index = t.root.join(".git/index");
            fs::write(&index, fs::read(&index).unwrap()).unwrap();
        }),
    ];
    all(whats.into_iter().map(|(what, change)| {
        let run = move || {
            let mut t = tree(false);
            // A busy machine can take longer than the clock of the disk.
            let kept = |t: &mut Tree| {
                change(t);
                t.full();
                pause();
                t.stands()
            };
            assert!((0..5).any(|_| !kept(&mut t)), "{what}");
            t.old();
            assert!(t.stands(), "{what}: later");
        };
        (what.to_owned(), Box::new(run) as _)
    }));
}
