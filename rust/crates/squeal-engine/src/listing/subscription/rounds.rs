//! Somebody writes while a look reads, so it fails and is repeated for its hints
//! and the newer ones, as `assembly/writer.rs` does it. Each time a look at
//! everything says whether that was right.
use super::*;
use std::{
    fs,
    process::{Command, Stdio},
    time::{SystemTime, UNIX_EPOCH},
};

mod top;

const FOLDERS: [&str; 10] = [
    "a", "a/b", "a/b/c", "a/b/c/d", "a/x", "out", "out/in", "e", "e/f", "gone",
];
const NAMES: [&str; 6] = ["file", "new", "in", "f", "d", "later"];
/// What the tests read: some are there, and git ignores some.
const EXACT: [&str; 9] = [
    "a/file",
    "a/new",
    "a/b/file",
    "a/b/c/d/file",
    "out/file",
    "out/in/new",
    "e/new",
    "e/f/file",
    "gone/file",
];

type Known = (views::Views, trees::Trees, Rules);
struct Tree {
    dir: PathBuf,
    ledger: Ledger,
    listing: Listing,
    watch: Watch,
    now: u64,
    /// Looks that failed, and looks at a few names after such a one.
    failed: usize,
    repeated: usize,
}
impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.dir).unwrap();
    }
}
/// Errors are part of it: most changes cannot be done where they fall.
fn sh(at: &Path, script: &str) {
    let mut sh = Command::new("/bin/sh");
    sh.args(["-c", script]).current_dir(at);
    sh.stdout(Stdio::null()).stderr(Stdio::null());
    sh.status().unwrap();
}

/// Apart from the pauses around each change, all was long ago.
fn wall() -> i64 {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    now.as_millis() as i64 + 10_000
}

impl Tree {
    /// Its git first does the next of the changes in `meanwhile`: where a look asks
    /// which names are ignored, and has walked to them, or at any call.
    fn new(name: &str) -> io::Result<Self> {
        let dir = std::env::temp_dir().canonicalize()?;
        let dir = dir.join(format!("squeal-repeats-{name}-{}", std::process::id()));
        let root = dir.join("repo");
        for folder in &FOLDERS[..9] {
            fs::create_dir_all(root.join(folder))?;
            fs::write(root.join(folder).join("file"), "x")?;
        }
        fs::create_dir(dir.join("meanwhile"))?;
        fs::write(root.join(".gitignore"), "out/\n*.tmp\n*.dir/\n")?;
        // Another process writes the program, or a child of another test could
        // hold it open while it is started.
        let program = format!(
            "#!/bin/sh\nexport PATH=/usr/bin:/bin\nfor next in '{0}'/meanwhile/*; do\n\
             [ -f \"$next\" ] || break\n\
             case \"$next$*\" in *any*|*check-ignore*) ;; *) break ;; esac\nmv \"$next\" '{0}/now'\n\
             (cd '{0}/repo' && . '{0}/now') < /dev/null > /dev/null 2>&1\nbreak\ndone\n\
             exec /usr/bin/git \"$@\"\n",
            dir.display()
        );
        fs::write(dir.join("program"), program)?;
        sh(
            &dir,
            "/usr/bin/git init -q repo; /usr/bin/git -C repo add a e/file; \
             /usr/bin/install -m 755 program git",
        );
        let env = WorktreeEnv::new(
            root.clone(),
            dir.clone(),
            dir.clone(),
            dir.join("git"),
            None,
            [("GIT_CONFIG_NOSYSTEM".into(), "1".into())].into(),
        )?;
        let mut ledger = Ledger::default();
        let mut listing = Listing::new(&env, Duration::from_secs(20))?;
        for top in ["a", "out"] {
            let top = ledger.intern(top.as_bytes())?;
            listing.follow(Some(top));
        }
        for name in ["a/", "out/", "e/", "e/f/", "gone/", "e/later/"] {
            listing.name(&mut ledger, name)?;
        }
        let exact = EXACT.map(|name| ledger.intern(name.as_bytes()).unwrap());
        listing.set_extras(&exact);
        let watch = Watch::start(&root, listing.watch_spec(&ledger)?, 0)?;
        let mut tree = Self {
            dir,
            ledger,
            listing,
            watch,
            now: 0,
            failed: 0,
            repeated: 0,
        };
        tree.follow();
        Ok(tree)
    }
    fn hints(&mut self) -> Option<Hints> {
        // What is there is read at the first call, and has rested at the second.
        let first = self.watch.drain(self.now);
        self.now += 110;
        let second = self.watch.drain(self.now);
        match (first, second) {
            (Some(one), Some(two)) => Some(one.and(two)),
            (one, two) => one.or(two),
        }
    }
    /// Takes all hints in. Like the engine, a look does without its last
    /// comparison after three that failed.
    fn follow(&mut self) {
        let (mut due, mut in_a_row) = (None::<Hints>, 0);
        loop {
            let newer = self.hints();
            let hints = match (due.take(), newer) {
                (Some(old), Some(new)) => old.and(new),
                (old, new) => match old.or(new) {
                    Some(hints) => hints,
                    None => return,
                },
            };
            self.listing.set_moving(in_a_row >= 3);
            let (ledger, watch, now) = (&mut self.ledger, &mut self.watch, self.now);
            let narrow = !hints.reconcile && hints.lost.is_none();
            match self
                .listing
                .stage_attached(ledger, watch, &hints, now, wall())
            {
                Ok(pass) => {
                    self.repeated += usize::from(narrow && in_a_row > 0);
                    self.listing.accept(ledger, pass).unwrap();
                    in_a_row = 0;
                }
                Err(e) => {
                    assert_eq!(e.kind(), io::ErrorKind::WouldBlock, "{e}");
                    (self.failed, in_a_row) = (self.failed + 1, in_a_row + 1);
                    let reconcile = !repeats(&hints, &e);
                    due = Some(Hints { reconcile, ..hints });
                }
            }
        }
    }
    fn differ(&self, old: &Known, new: &Known) -> Vec<String> {
        let name = |id: PathId| path(self.ledger.paths().require(id).unwrap()).to_owned();
        let mut all = vec![];
        for (dir, now) in &new.0 {
            if old.0.get(dir) != Some(now) {
                all.push(format!("folder {:?}", dir.map(name)));
            }
        }
        for dir in old.0.keys().filter(|dir| !new.0.contains_key(dir)) {
            all.push(format!("gone folder {:?}", dir.map(name)));
        }
        if old.1 != new.1 {
            all.push("trees".into());
        }
        let sets = |r: &Rules| {
            [
                r.unlisted_links.clone(),
                r.links.keys().copied().collect(),
                r.leading.clone(),
                r.executable.clone(),
                r.held.clone(),
                r.outside.clone(),
                r.standing.clone(),
                r.closed.clone(),
                r.nested.clone(),
                r.folders.clone(),
            ]
        };
        for (n, (old, new)) in sets(&old.2).iter().zip(&sets(&new.2)).enumerate() {
            for id in old.symmetric_difference(new) {
                all.push(format!("rule {n} {:?} {}", name(*id), new.contains(id)));
            }
        }
        all
    }
    /// Nothing may be known that a look at everything does not say too.
    fn check(&mut self, what: &str) {
        let known = |l: &Listing| (l.views.clone(), l.trees.clone(), l.rules.clone());
        let before = known(&self.listing);
        let all = Hints {
            paths: vec![],
            reconcile: true,
            lost: Some(squeal_watch::Loss::Dropped),
        };
        self.listing.set_moving(false);
        let (ledger, watch) = (&mut self.ledger, &mut self.watch);
        let pass = self
            .listing
            .stage_attached(ledger, watch, &all, self.now, wall());
        let pass = pass.unwrap();
        let missed: Vec<_> = (pass.revision().changes().iter())
            .map(|c| path(self.ledger.paths().require(c.path).unwrap()))
            .collect();
        assert!(missed.is_empty(), "{missed:?} missed after {what}");
        self.listing.accept(&mut self.ledger, pass).unwrap();
        let now = known(&self.listing);
        let differ = self.differ(&before, &now);
        assert!(differ.is_empty(), "{differ:?} missed after {what}");
        // The look may have asked for another because the watch changed.
        self.follow();
        let git = Status::read(&self.listing.repo.tree().unwrap()).unwrap();
        let synced = self.listing.synced.as_ref().unwrap();
        assert_eq!(synced.excluded, git.excluded, "left out after {what}");
        for name in git.excluded.iter().map(PathBuf::as_path) {
            assert!(!self.watch.covers(&name.join("any")), "{name:?} {what}");
        }
        for name in FOLDERS.map(Path::new) {
            let out = name.ancestors().any(|dir| git.excluded.contains(dir));
            assert_eq!(
                self.watch.covers(&name.join("any")),
                !out,
                "{name:?} {what}"
            );
        }
    }
}

/// `hidden`: these folders move all the time, and no look lists them (032-1394).
fn rounds(name: &str, mut seed: u64, hidden: &[&str]) -> io::Result<()> {
    let mut next = move |below: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % below
    };
    let mut tree = Tree::new(name)?;
    let root = tree.dir.join("repo");
    for dir in hidden {
        let dir = tree.ledger.intern(dir.as_bytes())?;
        tree.listing.hide(Some(dir));
    }
    tree.watch.request_reconcile();
    tree.follow();
    let mut size = 1;
    for round in 0..50 {
        // Half of it happens in one folder, so most looks have walked there.
        let here = FOLDERS[next(FOLDERS.len())];
        let mut change = || {
            let mut name = |file: bool| {
                let folder = match next(2) {
                    0 => here,
                    _ => FOLDERS[next(FOLDERS.len())],
                };
                match file || next(2) == 0 {
                    true => format!("{folder}/{}", NAMES[next(NAMES.len())]),
                    false => folder.to_owned(),
                }
            };
            let (file, one, two) = (name(true), name(false), name(false));
            size += 1; // of another size each time
            match next(16) {
                0..6 => format!("printf %0{size}d 0 > {file}"),
                6 => format!("printf %0{size}d 0 > new; mv -T new {file}"),
                7 => format!("mkdir -p {one}"),
                8 => format!("rm {file}"),
                9 => format!("rm -r {one}"),
                10 => format!("mv -T {one} {two}"),
                11 => format!("mv {one} aside; mv aside {one}"),
                12 => format!("mv {one} aside; mkdir {one}; cp aside/* {one}; rm -r aside"),
                13 => format!("ln -s {} {one}", two.rsplit('/').next().unwrap()),
                14 => format!("touch {file}; rm {file}"),
                _ => format!("mkdir {one}/.git; sleep 0.01; rmdir {one}/.git"),
            }
        };
        let asks = format!("mkdir -p {here}; printf %0{}d 0 > {here}/later", 90 + round);
        let ignores = match round % 6 {
            2 => "printf 'out/\n*.tmp\n*.dir/\n' > .gitignore",
            5 => "printf 'f/\nlater\nx/\nd/\n' > .gitignore",
            _ => "",
        };
        let first = [&change(), ignores, &change(), &asks].join("\n");
        // The first is one that a look notices: a name comes there.
        let mut during = vec![format!("{}\ntouch {here}/{round}", change())];
        during.extend((0..round % 5).map(|_| change()));
        sh(&root, &first);
        for (n, change) in during.iter().enumerate() {
            let script = format!("sleep 0.012\n{change}\nsleep 0.012\n");
            let when = ["", "", "-any"][n % 3];
            fs::write(tree.dir.join(format!("meanwhile/{n}{when}")), script)?;
        }
        std::thread::sleep(Duration::from_millis(12));
        tree.follow();
        // Those that no call has reached.
        for left in fs::read_dir(tree.dir.join("meanwhile"))? {
            fs::remove_file(left?.path())?;
        }
        // Nobody tells of a folder that git ignores. Each look asks for it, also
        // one for another file, which reads no file that an earlier one missed.
        sh(&root, &format!("sleep 0.012; printf %0{size}d 0 > other"));
        tree.follow();
        tree.check(&format!("{round}: {first:?}, then {during:?}"));
    }
    if !hidden.is_empty() {
        tree.listing.restless = Default::default();
        tree.watch.request_reconcile();
        tree.follow();
        tree.check("they are listed again");
    }
    println!("{} failed, {} repeated", tree.failed, tree.repeated);
    assert!(tree.failed > 10 && tree.repeated > 5);
    Ok(())
}

#[test]
fn a_look_that_failed_and_its_repeat_miss_nothing() -> io::Result<()> {
    rounds("1", 1385, &[])
}
#[test]
fn nor_with_other_changes() -> io::Result<()> {
    rounds("2", 2770, &[])
}
#[test]
fn nor_with_others_again() -> io::Result<()> {
    rounds("3", 4155, &[])
}
#[test]
fn nor_in_a_hidden_folder() -> io::Result<()> {
    rounds("4", 1394, &["a", "out"])
}
#[test]
fn nor_below_a_folder_that_is_listed() -> io::Result<()> {
    rounds("5", 2788, &["a/b", "e", "out/in"])
}

/// Below a hidden folder the watch is not told of each ignored folder that comes
/// or goes. But what git lists from now on has to be told.
#[test]
fn what_git_no_longer_ignores_is_told_in_a_hidden_folder() -> io::Result<()> {
    let mut tree = Tree::new("listed-again")?;
    let root = tree.dir.join("repo");
    sh(&root, "mkdir a/old.dir a/out.dir; touch a/out.dir/file");
    tree.follow();
    let dir = tree.ledger.intern(b"a")?;
    tree.listing.hide(Some(dir));
    tree.watch.request_reconcile();
    tree.follow();
    let told = |tree: &mut Tree, name: &str| {
        sh(&root, &format!("sleep 0.012; echo x >> {name}"));
        let paths = tree.hints().map_or(vec![], |hints| hints.paths);
        tree.watch.request_reconcile(); // these hints are taken
        tree.follow();
        paths.iter().any(|path| path == Path::new(name))
    };
    assert!(!told(&mut tree, "a/out.dir/file"));
    sh(
        &root,
        "sleep 0.012; rmdir a/old.dir; mkdir a/new.dir; touch a/new.dir/file",
    );
    let hints = tree.hints().unwrap();
    assert!(!hints.reconcile, "{hints:?}");
    let (ledger, watch) = (&mut tree.ledger, &mut tree.watch);
    let pass = (tree.listing).stage_attached(ledger, watch, &hints, tree.now, wall())?;
    tree.listing.accept(ledger, pass)?;
    // The watch goes on, so it asks for no look at everything.
    let asks = tree.hints().is_some_and(|hints| hints.reconcile);
    assert!(!asks && !told(&mut tree, "a/new.dir/file"));
    sh(&root, "printf 'out/\n*.tmp\n' > .gitignore");
    tree.follow();
    assert!(told(&mut tree, "a/out.dir/file"));
    tree.check("another list of ignored files");
    Ok(())
}

/// Git names nothing below a folder that holds only ignored files, or that is not
/// there. So nobody but the watch tells of the first file that it does not ignore.
#[test]
fn the_first_file_that_git_lists_in_a_hidden_folder_is_told() -> io::Result<()> {
    let mut missed = vec![];
    let keeps = "printf 'out/\n*.tmp\n' > .gitignore";
    let back = "mkdir -p a/b/out.dir";
    // What is ignored at first, how that ends, and what comes before the file.
    for (n, (ignored, ends, then)) in [
        ("", keeps, ""),
        // Another list of git says so.
        (
            "echo '*.dir/' > a/.gitignore; echo > .gitignore",
            "echo '*.tmp' > a/.gitignore",
            "",
        ),
        (
            "echo '*.dir/' > .git/info/exclude; echo '*.tmp' > .gitignore",
            "echo > .git/info/exclude; touch a/x/other",
            "",
        ),
        (
            "echo '*.dir/' > ../global; git config core.excludesFile $PWD/../global; echo '*.tmp' > .gitignore",
            "echo > ../global; touch a/x/other",
            "",
        ),
        // The folder is away meanwhile.
        ("", "rm -r a/b/out.dir; touch a/b/o", &format!("{keeps};{back}")),
        ("", &format!("rm -r a/b/out.dir; {keeps}"), back),
        ("", &format!("mv a/b/out.dir aside; {keeps}"), "mv aside a/b/out.dir"),
        ("", "mv a/b/out.dir a/b/plain; mkdir a/b/out.dir; touch a/b/o", "rmdir a/b/out.dir; mv a/b/plain a/b/out.dir; echo > .gitignore"),
        // One above it is ignored first.
        ("", "echo b/ >> .gitignore; touch a/o", &format!("{keeps};{back}")),
        // Another branch.
        (
            "git add .gitignore; git commit -qm 1; git checkout -qb other; echo '*.tmp' > .gitignore; git commit -qam 2; git checkout -q -",
            "git checkout -q other",
            "",
        ),
        // A repository of its own.
        ("echo '*.tmp' > .gitignore; git init -q a/b/out.dir", "rm -r a/b/out.dir/.git; touch a/x/other", ""),
    ]
    .iter()
    .enumerate()
    {
        let mut tree = Tree::new(&format!("first-file-{n}"))?;
        let root = tree.dir.join("repo");
        let sh = |script: &str| sh(&root, &format!("sleep 0.012; {script}; sleep 0.012"));
        sh("git config user.name a; git config user.email a@b.c");
        sh(ignored);
        sh("mkdir -p a/b/out.dir; touch a/b/out.dir/first.tmp");
        tree.follow();
        let dir = tree.ledger.intern(b"a")?;
        if std::env::var_os("CONTROL").is_none() { tree.listing.hide(Some(dir)); } else { let _ = dir; }
        tree.watch.request_reconcile();
        tree.follow();
        let out = |tree: &Tree| {
            let synced = tree.listing.synced.as_ref().unwrap();
            synced.excluded.contains(Path::new("a/b/out.dir"))
        };
        assert!(out(&tree), "{n} {:?}", tree.listing.synced.as_ref().unwrap().excluded);
        sh(ends);
        tree.follow();
        if !then.is_empty() {
            sh(then);
            tree.follow();
        }
        sh("echo x > a/b/out.dir/new.test.js");
        let hints = tree.hints();
        let name = Path::new("a/b/out.dir/new.test.js");
        let told = hints.as_ref().is_some_and(|h| h.reconcile || h.paths.iter().any(|p| p == name));
        if !told {
            missed.push(format!("{n} {ends}; {then}: {hints:?}"));
        }
    }
    assert!(missed.is_empty(), "{missed:#?}");
    Ok(())
}

/// A look takes its time. One that began too soon to list the folder did not list it,
/// though it stands still for long enough at the end.
#[test]
fn a_look_lists_a_folder_again_or_leaves_it_hidden() -> io::Result<()> {
    for (began, lists) in [(1_180, false), (1_200, true)] {
        let mut tree = Tree::new(&format!("straddles-{began}"))?;
        let dir = Some(tree.ledger.intern(b"a")?);
        tree.listing.hide_still("a", dir, 1_000);
        tree.watch.request_reconcile();
        tree.follow();
        tree.listing.set_frees(true);
        let none = Hints {
            paths: vec![],
            reconcile: false,
            lost: None,
        };
        let (ledger, watch) = (&mut tree.ledger, &mut tree.watch);
        let mut pass = tree
            .listing
            .stage_attached(ledger, watch, &none, began, wall())?;
        let moves = (0, 0, false);
        tree.listing
            .note_moves(ledger, &mut pass, 1_245, moves, |_| false);
        tree.listing.accept(ledger, pass)?;
        let listed = tree.listing.views[&dir]
            .as_ref()
            .is_some_and(|read| read.listed());
        assert_eq!(
            (listed, tree.listing.restless.hides(dir)),
            (lists, !lists),
            "{began}"
        );
    }
    Ok(())
}
