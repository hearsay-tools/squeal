//! 032-1357. The names that git listed for the last look stand for what it would
//! list now, or git is asked. Each case compares them with git's answer.
use super::*;
use crate::listing::RawPaths;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::PathBuf;

/// Git, which first does what `during` says, once: `<verb>` and a shell line.
const GIT: &str = r#"#!/bin/sh
for verb; do case $verb in status|ls-files) break;; esac; done
if [ -f "$HOME/log" ]; then echo "$*" >> "$HOME/log"; fi
if [ -f "$HOME/$verb" ]; then mv "$HOME/$verb" "$HOME/now"; . "$HOME/now"; fi
exec /usr/bin/git "$@"
"#;

struct Tree {
    tmp: PathBuf,
    root: PathBuf,
    ledger: Ledger,
    listing: Listing,
    watch: Watch,
    now: u64,
}

impl Tree {
    fn new(name: &str, linked: bool) -> Self {
        let tmp = std::env::temp_dir().join(format!("squeal-names-{name}-{}", std::process::id()));
        let main = tmp.join("main");
        for dir in ["src/deep", "db", "empty", "out"] {
            fs::create_dir_all(main.join(dir)).unwrap();
        }
        fs::create_dir(tmp.join("tmp")).unwrap();
        git(&main, &["init", "-q"]);
        for file in ["src/a", "src/deep/b", "db/tracked"] {
            fs::write(main.join(file), "text").unwrap();
        }
        fs::write(main.join(".gitignore"), "out/\n*.log\n").unwrap();
        git(&main, &["add", "-A"]);
        git(&main, &["commit", "-q", "-m", "first"]);
        let mut root = main.clone();
        if linked {
            root = tmp.join("linked");
            git(&main, &["worktree", "add", "-q", root.to_str().unwrap()]);
            fs::create_dir(root.join("empty")).unwrap();
            fs::create_dir(root.join("out")).unwrap();
        }
        fs::write(root.join("out/build"), "text").unwrap();
        fs::write(root.join("db/new"), "text").unwrap();
        let program = tmp.join("git");
        // Another process writes the program: one that a test beside this one
        // starts meanwhile would hold the file open, and then it cannot run.
        fs::write(tmp.join("git.sh"), GIT).unwrap();
        let mut install = Command::new("install");
        install.args(["-m", "755"]).arg(tmp.join("git.sh"));
        assert!(install.arg(&program).status().unwrap().success());
        let home = tmp.clone().into_os_string();
        let vars = [
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
            ("HOME".into(), home),
            ("PATH".into(), "/usr/bin:/bin".into()),
        ];
        let env = WorktreeEnv::new(
            root.clone(),
            tmp.join("tmp"),
            tmp.clone(),
            program,
            None,
            vars.into(),
        )
        .unwrap();
        let ledger = Ledger::default();
        let listing = Listing::new(&env, Duration::from_secs(20)).unwrap();
        let spec = listing.watch_spec(&ledger).unwrap();
        let watch = Watch::start(&root, spec, 0).unwrap();
        let mut tree = Self {
            tmp,
            root,
            ledger,
            listing,
            watch,
            now: 0,
        };
        // Somebody wants the names, so the looks keep them from now on.
        tree.listing.raw_paths().unwrap();
        tree.settle();
        tree
    }
    fn look(&mut self, batch: &Batch) {
        let (ledger, watch) = (&mut self.ledger, &mut self.watch);
        let pass = self
            .listing
            .stage_attached(ledger, watch, batch, self.now, 0);
        self.listing.accept(ledger, pass.unwrap()).unwrap();
    }
    /// Looks until the watch has nothing more to tell.
    fn settle(&mut self) {
        for _ in 0..8 {
            self.now += 600;
            let Some(batch) = self.watch.drain(self.now) else {
                return;
            };
            self.look(&batch);
        }
        panic!("the looks do not end");
    }
    /// After a look at everything, which can ask for another watch.
    fn rest(&mut self) {
        self.settle();
        self.full();
        self.settle();
    }
    fn full(&mut self) {
        self.look(&Batch {
            paths: vec![],
            reconcile: true,
            lost: None,
        });
    }
    fn write(&self, name: &str, text: &str) {
        fs::write(self.root.join(name), text).unwrap();
    }
    fn mode(&self, name: &str, mode: u32) {
        fs::set_permissions(self.root.join(name), fs::Permissions::from_mode(mode)).unwrap();
    }
    fn names(&mut self, stand: bool) -> RawPaths {
        self.listing.set_names_stand(stand);
        self.listing.raw_paths().unwrap()
    }
    /// Whether the names came from the last look. They are git's in any case.
    fn known(&mut self, case: &str) -> bool {
        let quiet = self.watch.is_quiet();
        self.listing.set_names_stand(quiet);
        let known = self.listing.known_paths().is_some();
        let said = self.names(quiet);
        let now = self.names(false);
        let list = |names: &RawPaths| String::from_utf8_lossy(&names.raw).into_owned();
        assert_eq!(list(&said), list(&now), "{case}");
        assert!(said.shut == now.shut, "{case}");
        known
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        for dir in ["db", "empty", "src/deep", "out"] {
            let all = fs::Permissions::from_mode(0o755);
            let _ = fs::set_permissions(self.root.join(dir), all);
        }
        let _ = fs::remove_dir_all(&self.tmp);
    }
}

type Change = fn(&Tree);
const CHANGES: [(&str, Change); 27] = [
    ("edit", |t| t.write("src/a", "new")),
    ("new file", |t| t.write("src/deep/new", "")),
    ("new folder", |t| {
        fs::create_dir(t.root.join("more")).unwrap();
        t.write("more/file", "");
    }),
    ("deleted", |t| {
        fs::remove_file(t.root.join("db/new")).unwrap()
    }),
    ("renamed", |t| {
        fs::rename(t.root.join("db/new"), t.root.join("db/other")).unwrap();
    }),
    ("atomic save", |t| {
        t.write("src/a.tmp", "new");
        fs::rename(t.root.join("src/a.tmp"), t.root.join("src/a")).unwrap();
    }),
    ("link", |t| symlink("a", t.root.join("src/link")).unwrap()),
    (".gitignore", |t| t.write(".gitignore", "out/\nnew\n")),
    (".gitignore below", |t| t.write("db/.gitignore", "new\n")),
    ("info/exclude", |t| {
        let main = t.tmp.join("main/.git/info");
        fs::create_dir_all(&main).unwrap();
        fs::write(main.join("exclude"), "new\n").unwrap();
    }),
    ("default list", |t| {
        fs::create_dir_all(t.tmp.join(".config/git")).unwrap();
        fs::write(t.tmp.join(".config/git/ignore"), "new\n").unwrap();
    }),
    ("another list", |t| {
        fs::write(t.tmp.join("list"), "new\n").unwrap();
        fs::write(t.tmp.join(".gitconfig"), "[core]\nexcludesFile = ~/list\n").unwrap();
    }),
    ("git add", |t| git(&t.root, &["add", "db/new"])),
    ("git add -f", |t| git(&t.root, &["add", "-f", "out/build"])),
    ("git rm --cached", |t| {
        git(&t.root, &["rm", "-q", "--cached", "src/a"]);
    }),
    ("assume-unchanged", |t| {
        git(&t.root, &["update-index", "--assume-unchanged", "src/a"]);
    }),
    ("commit", |t| {
        git(&t.root, &["add", "-A"]);
        git(&t.root, &["commit", "-q", "-m", "next"]);
    }),
    ("branch", |t| {
        git(&t.root, &["checkout", "-q", "-b", "other"]);
        git(&t.root, &["rm", "-q", "src/a"]);
        git(&t.root, &["commit", "-q", "-m", "next"]);
    }),
    ("repository in a folder", |t| {
        git(&t.root.join("empty"), &["init", "-q"]);
        t.write("empty/file", "");
    }),
    ("folder becomes a repository", |t| {
        git(&t.root.join("db"), &["init", "-q"]);
    }),
    ("ignored folder becomes a file", |t| {
        fs::remove_dir_all(t.root.join("out")).unwrap();
        t.write("out", "");
    }),
    ("closed", |t| t.mode("db", 0)),
    ("closed below", |t| t.mode("src/deep", 0)),
    ("closed and empty", |t| t.mode("empty", 0)),
    ("closed and ignored", |t| t.mode("out", 0)),
    ("moved away", |t| {
        fs::rename(t.root.join("db"), t.tmp.join("db")).unwrap();
    }),
    ("edit in git's own folder", |t| {
        git(&t.root, &["config", "core.ignoreCase", "true"]);
    }),
];

/// Cases that change no name. The index or the settings still moved there.
const NOT_TOLD: [&str; 1] = ["closed and ignored"];

#[test]
fn a_change_after_the_look_is_in_the_names_before_any_batch_has_it() {
    for linked in [false, true] {
        for (case, change) in CHANGES {
            let case = format!("{case}, linked: {linked}");
            let mut t = Tree::new("after", linked);
            assert!(t.known(&case), "{case}: nothing came");
            change(&t);
            let known = t.known(&case);
            if !NOT_TOLD.iter().any(|name| case.starts_with(name)) {
                assert!(!known, "{case}");
            }
            // And the next looks have it, and can answer again.
            t.rest();
            // A listing with an untracked repository in it is never kept.
            let kept = !t.root.join("empty/.git").exists();
            assert_eq!(t.known(&case), kept, "{case}: after the looks");
        }
    }
}

/// The file comes while git answers for the look whose names are used later.
#[test]
fn what_comes_while_git_lists_for_the_look_is_no_part_of_an_old_answer() {
    for verb in ["status", "ls-files"] {
        for what in [
            ": > src/during",
            "rm db/new",
            "mkdir -p x/y && : > x/y/z",
            "mkdir x && mv db/new x",
            "chmod 0 db",
            "echo new > db/.gitignore",
            "/usr/bin/git add db/new",
            "/usr/bin/git init -q empty && : > empty/f",
        ] {
            let case = format!("{verb}: {what}");
            let mut t = Tree::new("during", false);
            // An edit, so this look asks for both lists.
            t.write("src/other", "");
            t.now += 600;
            let _ = t.watch.drain(t.now);
            t.now += 600;
            let batch = t.watch.drain(t.now).unwrap_or(Batch {
                paths: vec!["src/other".into()],
                reconcile: false,
                lost: None,
            });
            let line = format!("cd '{}' && {{ {what}; }}\n", t.root.display());
            fs::write(t.tmp.join(verb), line).unwrap();
            let (ledger, watch) = (&mut t.ledger, &mut t.watch);
            let pass = t.listing.stage_attached(ledger, watch, &batch, t.now, 0);
            assert!(t.tmp.join("now").exists(), "{case}: git was not asked");
            match pass {
                Ok(pass) => t.listing.accept(ledger, pass).unwrap(),
                Err(e) => println!("{case}: {e}"),
            }
            assert!(!t.known(&case), "{case}");
            t.rest();
            // A listing with an untracked repository in it is never kept.
            let kept = !t.root.join("empty/.git").exists();
            assert_eq!(t.known(&case), kept, "{case}: after the looks");
        }
    }
}

/// The watch takes a new input in, and forgets the names that wait.
#[test]
fn a_name_that_waits_while_the_watch_grows_is_not_forgotten() {
    let mut t = Tree::new("grows", false);
    let more = t.ledger.intern(b"src/deep/more").unwrap();
    t.write("src/new", "");
    // It is read, but is in no batch yet.
    assert!(!t.watch.is_quiet());
    t.listing.set_extras(&[more]);
    t.listing.watch_extras(&t.ledger, &mut t.watch).unwrap();
    assert!(!t.known("before the look"));
    t.listing.set_known(true);
    let looks = t.listing.git_looks();
    t.settle();
    assert!(t.listing.git_looks() > looks);
    assert!(t.known("after the look"));
}

/// Two worktrees of one repository: each has its own index and its own names.
#[test]
fn a_change_in_one_worktree_leaves_the_names_of_the_other() {
    let mut a = Tree::new("two", true);
    let main = a.tmp.join("main");
    fs::write(main.join("src/new"), "").unwrap();
    git(&main, &["add", "-A"]);
    assert!(a.known("the other one was edited"));
    a.write("src/mine", "");
    assert!(!a.known("this one was edited"));
    a.settle();
    // The list of ignored files is for both.
    fs::write(main.join(".git/info/exclude"), "mine\n").unwrap();
    assert!(!a.known("the list of both"));
}

/// A list that git cannot give, and that only the next keys want, stops no look.
/// It is not asked for again at each look.
#[test]
fn names_that_git_does_not_give_fail_no_look() {
    let mut t = Tree::new("refused", false);
    t.listing.set_moving(true);
    t.write("src/new", "");
    t.settle();
    t.full();
    t.listing.set_moving(false);
    assert!(!t.known("a look that may leave out a folder"));
    let fails = t.tmp.join("ls-files");
    for asks in [true, false] {
        fs::write(&fails, "echo 'fatal: no list' >&2; exit 128\n").unwrap();
        t.full();
        assert_eq!(fails.exists(), !asks);
    }
    fs::remove_file(&fails).unwrap();
    assert!(!t.known("no list was given"));
    t.write("src/newer", "");
    t.settle();
    assert!(t.known("git status says something else"));
}

/// A hook has little time, and each call of git takes some of it.
#[test]
fn a_comparison_reads_the_settings_only_if_it_finds_something() {
    let compare = |t: &mut Tree| {
        fs::write(t.tmp.join("log"), "").unwrap();
        let end = std::time::Instant::now() + Duration::from_secs(20);
        t.listing.set_deadline(Some(end));
        // As `compare`: also what the watch holds back for a moment.
        t.watch.request_reconcile();
        let batch = t.watch.drain(t.now).unwrap();
        t.look(&batch);
        t.listing.set_deadline(None);
        let calls = fs::read_to_string(t.tmp.join("log")).unwrap();
        fs::remove_file(t.tmp.join("log")).unwrap();
        calls.lines().filter(|l| l.starts_with("config")).count()
    };
    let asks = |t: &mut Tree| {
        let before = t.listing.git_looks();
        t.listing.set_known(true);
        t.full();
        t.listing.git_looks() > before
    };
    let mut t = Tree::new("compared", false);
    t.rest();
    assert_eq!(compare(&mut t), 0);
    assert!(t.known("nothing"));
    assert!(!asks(&mut t), "nothing");
    // The listing after an edit that a hook found takes what the hook saw.
    t.write("src/a", "new");
    t.write("src/new", "");
    assert_eq!(compare(&mut t), 1);
    assert!(t.known("edit"));
    assert!(!asks(&mut t), "edit");
    drop(t);
    for (case, change) in CHANGES {
        let mut t = Tree::new("compared-change", false);
        t.rest();
        change(&t);
        compare(&mut t);
        // Compares them with git's answer.
        t.known(case);
    }
    // Settings that change beside an edit, and alone.
    for edit in [true, false] {
        let mut t = Tree::new("compared-settings", false);
        t.rest();
        git(&t.root, &["config", "core.ignoreCase", "true"]);
        if edit {
            t.write("src/a", "new");
        }
        compare(&mut t);
        assert!(!t.known("settings"), "{edit}");
        assert!(asks(&mut t), "settings {edit}");
        assert!(t.known("settings, later"), "{edit}");
    }
}
#[test]
fn review_when_git_settings_move() {
    let mut bad = vec![];
    for (mode, file, text) in [
        ("global", ".gitconfig", "[core]\nexcludesFile = ~/omit\n"),
        ("ignore", ".config/git/ignore", "new\n"),
        ("exclude", "main/.git/info/exclude", "new\n"),
        ("setting", ".gitconfig", "[core]\nignoreCase = true\n"),
    ] {
        for when in ["before", "during", "after", "revert", "mid"] {
            for edit in [false, true] {
                let mut t = Tree::new("review", false);
                fs::create_dir_all(t.tmp.join(".config/git")).unwrap();
                fs::write(t.tmp.join("omit"), "new\n").unwrap();
                fs::write(t.tmp.join(file), "").unwrap();
                t.write(".gitignore", "out/\n*.log\nnew\n");
                t.rest();
                let set = format!("printf '%s' '{text}' > \"$HOME/{file}\"\n");
                t.write(".gitignore", if mode=="setting" {"out/\n*.log\nNEW\n"} else {"out/\n*.log\n"});
                if edit { t.write("src/a", "changed"); }
                match when {
                    "before"=>fs::write(t.tmp.join(file),text).unwrap(),
                    "during"=>fs::write(t.tmp.join("status"),&set).unwrap(),
                    "after"=>(),
                    "revert"=>{
                        fs::write(t.tmp.join(file),text).unwrap();
                        fs::write(t.tmp.join("ls-files"),format!("/usr/bin/git \"$@\" || exit 1\n: > \"$HOME/{file}\"\nexit 0\n")).unwrap();
                    },
                    "mid"=>{
                        fs::write(t.tmp.join("status"),format!("/usr/bin/git \"$@\" || exit 1\n{set}\nexit 0\n")).unwrap();
                    },
                    _=>unreachable!(),
                }
                fs::write(t.tmp.join("log"), "").unwrap();
                t.listing.set_deadline(Some(std::time::Instant::now()+Duration::from_secs(20)));
                t.watch.request_reconcile();
                let batch=t.watch.drain(t.now).unwrap();
                t.look(&batch);
                t.listing.set_deadline(None);
                if when=="after" { fs::write(t.tmp.join(file),text).unwrap(); }
                let quiet = t.watch.is_quiet();
                t.listing.set_names_stand(quiet);
                let known = t.listing.known_paths().is_some();
                let said = t.names(quiet);
                let now = t.names(false);
                let has = |names:&RawPaths| names.raw.split(|&v|v==0).any(|p|p==b"db/new");
                let before = t.listing.git_looks();
                t.listing.set_known(quiet);
                t.full();
                let reused = before==t.listing.git_looks();
                let log=fs::read_to_string(t.tmp.join("log")).unwrap();
                let same=said.raw==now.raw;
                println!("SEEN {mode} {when} {edit}: quiet={quiet} known={known} reused={reused} said={} fresh={} same={same}",has(&said),has(&now));
                if !same { println!("MISMATCH {mode} {when} {edit}: {log}");bad.push((mode,when,edit)); }
            }
        }
    }
    assert!(bad.is_empty(),"{bad:?}");
}
