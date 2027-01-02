use super::{
    launch::{ENTRIES, TOTAL},
    *,
};
use squeal_json::{array, object};
use squeal_watch::{Batch, Watch};
use squeal_worktree::WorktreeEnv;
use std::{fs, process::Command, time::Duration};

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

fn git(root: &Path, args: &[&str]) {
    let out = Command::new("/usr/bin/git")
        .current_dir(root)
        .env_clear()
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "{args:?} {out:?}");
}

impl Tree {
    /// After one accepted pass over `files`.
    fn new(name: &str, ignore: &str, files: &[&str]) -> Self {
        let dir = std::env::temp_dir().join(format!("squeal-{name}-{}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let dir = dir.canonicalize().unwrap();
        let root = dir.join("repo");
        fs::create_dir(&root).unwrap();
        git(&root, &["init", "-q"]);
        fs::write(root.join(".gitignore"), ignore).unwrap();
        for f in files {
            put(&root, f);
        }
        let env = WorktreeEnv::new(
            root.clone(),
            dir.clone(),
            dir.clone(),
            "/usr/bin/git".into(),
            None,
            [("GIT_CONFIG_NOSYSTEM".into(), "1".into())].into(),
        )
        .unwrap();
        let ledger = Ledger::default();
        let listing = Listing::new(&env, Duration::from_secs(5)).unwrap();
        let watch = Watch::start(&root, listing.watch_spec(&ledger).unwrap(), 0).unwrap();
        let mut t = Self {
            dir,
            ledger,
            listing,
            watch,
        };
        assert!(t.listing.launch(&mut t.watch).is_none(), "no pass yet");
        t.pass(0).unwrap();
        t
    }
    fn root(&self) -> PathBuf {
        self.dir.join("repo")
    }
    fn pass(&mut self, now: u64) -> io::Result<()> {
        let batch = self.watch.drain(now).unwrap_or(Batch {
            paths: vec![],
            reconcile: true,
            lost: None,
        });
        let pass =
            self.listing
                .stage_attached(&mut self.ledger, &mut self.watch, &batch, now, 0)?;
        self.listing.accept(&mut self.ledger, pass)
    }
    fn launch(&self) -> Launch {
        self.listing.read_launch(TOTAL, None).unwrap().unwrap()
    }
    fn scratch(&self, launch: &Launch, rows: &[Value]) -> Scratch {
        let scratch = self
            .listing
            .scratch(&self.ledger, launch, rows, true, |_| (false, None));
        scratch.unwrap()
    }
    fn own(&self, launch: &Launch, rows: &[Value]) -> Vec<String> {
        let own = self.scratch(launch, rows);
        let mut own: Vec<_> = own
            .files
            .into_iter()
            .flat_map(|(f, paths)| paths.into_keys().map(move |p| format!("{} {p}", f.path)))
            .collect();
        own.sort();
        own
    }
}

fn put(root: &Path, name: &str) {
    fs::create_dir_all(root.join(name).parent().unwrap()).unwrap();
    fs::write(root.join(name), "x").unwrap();
}

fn row(file: &str, paths: &[&str], written: &[&str], rewritten: &[&str]) -> Value {
    let list = |l: &[&str]| Value::from(l.iter().map(|s| Value::from(*s)).collect::<Vec<_>>());
    object! {
        "testFile"=>TestFileRef::new("", file).json(), "paths"=>list(paths),
        "directories"=>array![], "written"=>list(written), "rewritten"=>list(rewritten)
    }
}

#[test]
fn a_name_two_runs_claim_is_no_runs_own() {
    let t = Tree::new("claims", "tmp/\n", &["a", "b"]);
    let mut launch = t.launch();
    let a = row("a", &["tmp/x"], &["tmp"], &["new", "mine"]);
    assert_eq!(
        t.own(&launch, std::slice::from_ref(&a)),
        ["a mine", "a new", "a tmp/x"]
    );
    // Both wrote it in one report: by the same rule or by one each.
    for (b, left) in [
        (row("b", &["tmp/x"], &["tmp"], &["new"]), &["a mine"][..]),
        (row("b", &[], &[], &["tmp/x"]), &["a mine", "a new"]),
        // Another file only read it. It is still an input there.
        (
            row("b", &["new", "tmp/x"], &[], &[]),
            &["a mine", "a new", "a tmp/x"],
        ),
    ] {
        assert_eq!(t.own(&launch, &[a.clone(), b]), left);
    }
    // A run that overlapped this one wrote it.
    let other = row("b", &[], &[], &["new"]);
    let other = t.scratch(&launch, &[other]);
    launch.share(&other);
    assert_eq!(t.own(&launch, &[a]), ["a mine", "a tmp/x"]);
}

/// The folded names are kept from the first question to the second. What another
/// run said in between still counts.
#[test]
fn a_name_that_another_run_claims_between_the_two_questions_is_not_own() {
    let mut t = Tree::new("between", "tmp/\n", &["a", "b"]);
    let mut launch = t.launch();
    let a = [row("a", &["tmp/x"], &["tmp"], &["new", "mine"])];
    launch.watched(&t.ledger, &a, &mut t.watch);
    assert_eq!(t.own(&launch, &a), ["a mine", "a new", "a tmp/x"]);
    let other = t.scratch(&t.launch(), &[row("b", &[], &[], &["new"])]);
    launch.share(&other);
    assert_eq!(t.own(&launch, &a), ["a mine", "a tmp/x"]);
    // The same without the names that were kept.
    launch.judged();
    assert_eq!(t.own(&launch, &a), ["a mine", "a tmp/x"]);
}

#[test]
fn only_a_complete_view_of_the_launch_proves_absence() {
    let mut t = Tree::new(
        "launch",
        "tmp/\n*.log\n",
        &["a", "src/One", "tmp/old/f", "src/x.log"],
    );
    let root = t.root();
    std::os::unix::fs::symlink("src", root.join("link")).unwrap();
    // What git names nowhere, and what no pass has seen.
    for silent in ["empty", "src/empty", "holds/a/b", "node_modules/x"] {
        fs::create_dir_all(root.join(silent)).unwrap();
    }
    drop(std::os::unix::net::UnixListener::bind(root.join("socket")).unwrap());
    t.pass(200).unwrap();
    git(&root, &["init", "-q", "nested"]);
    for late in ["nested/f", "late", "dir/late", "tmp/new"] {
        put(&root, late);
    }
    let shut = |mode| {
        let mode = std::os::unix::fs::PermissionsExt::from_mode(mode);
        fs::set_permissions(root.join("src/shut"), mode).unwrap();
    };
    fs::create_dir(root.join("src/shut")).unwrap();
    shut(0);
    let launch = t.launch();
    shut(0o755);
    // Not entered: a checkout can hold as much as this one.
    assert!(!launch.read.iter().any(|f| f.rel.starts_with("nested")));
    let stood = [
        "a",
        "src",
        "src/One",
        "src/one",
        "SRC/ONE",
        "tmp",
        "tmp/old",
        "tmp/old/f",
        // Nobody read that directory.
        "tmp/old/maybe",
        "tmp/new",
        "src/x.log",
        "late",
        "dir",
        "dir/late",
        "nested",
        "nested/f",
        "nested/maybe",
        "link",
        "link/f",
        "../out",
        "empty",
        "EMPTY",
        "src/empty",
        "holds",
        "holds/a",
        "holds/a/b",
        "socket",
        "socket/x",
        "src/shut",
        "src/shut/maybe",
        "node_modules",
        "node_modules/maybe",
        ".git/f",
    ];
    for p in stood {
        assert!(
            t.own(&launch, &[row("a", &[], &[], &[p])]).is_empty(),
            "{p}"
        );
    }
    for p in [
        "new",
        "src/new",
        "src/deep/new",
        "tmp/b",
        "tmp/b/f",
        "dir/other",
        "empty/new",
        "holds/a/new/f",
        "b.log",
    ] {
        assert_eq!(
            t.own(&launch, &[row("a", &[], &[], &[p])]),
            [format!("a {p}")]
        );
    }
}

#[test]
fn a_file_the_run_only_read_needs_git_to_ignore_it_below_a_written_directory() {
    let t = Tree::new("ignored", "tmp/\n*.log\n", &["a", "tmp/old", "src/f"]);
    let launch = t.launch();
    let paths = [
        "tmp/old",
        "tmp/child",
        "src/child",
        "src/child.log",
        "child.log",
    ];
    let a = |written: &[&str]| row("a", &paths, written, &[]);
    assert!(t.own(&launch, &[a(&[])]).is_empty());
    assert_eq!(t.own(&launch, &[a(&["tmp"])]), ["a tmp/child"]);
    assert_eq!(t.own(&launch, &[a(&["src"])]), ["a src/child.log"]);
}

/// 032-886. What a load looked for in vain. Whoever writes there, the run saw no file.
#[test]
fn a_name_that_a_load_missed_needs_no_ignore_rule() {
    let t = Tree::new("missed", "", &["a", "b", "src/f"]);
    let mut launch = t.launch();
    let missed = |file: &str, names: &[&str], random: &[&str]| {
        let row = row(file, names, &["gen"], &[]);
        let list = |names: &[&str]| names.iter().map(|&p| Value::from(p)).collect::<Vec<_>>();
        let mut fields = row.as_object().unwrap().clone();
        fields.insert("absent", list(names));
        fields.insert("temporary", list(random));
        Value::Object(fields)
    };
    let names = [
        "gen/x.js",
        "gen.js",
        "new/1/x.js",
        "src/x.js",
        "src/f",
        "tmp-1.js",
    ];
    let a = missed("a", &names, &["tmp-1.js"]);
    // Two tests can look for one name, and a third can have written it.
    let b = missed("b", &["src/x.js"], &[]);
    let scratch = t.scratch(&launch, &[a, b]);
    let of = |file| &scratch.files[&TestFileRef::new("", file)];
    let mut inputs: Vec<_> = of("a")
        .iter()
        .map(|(p, own)| (&**p, own.input.as_deref()))
        .collect();
    inputs.sort();
    let want = [
        ("gen.js", Some("gen.js")),
        ("gen/x.js", Some("gen")),
        ("new/1/x.js", Some("new")),
        ("src/x.js", Some("src/x.js")),
        ("tmp-1.js", None),
    ];
    assert_eq!(inputs, want);
    assert_eq!(of("b").len(), 1);
    // It says nothing to another run, which may write there.
    launch.share(&scratch);
    assert_eq!(
        t.own(&launch, &[row("b", &[], &[], &["gen.js"])]),
        ["b gen.js"]
    );
    let other = t.scratch(&launch, &[row("b", &[], &[], &["gen.js"])]);
    launch.share(&other);
    assert!(t.own(&launch, &[missed("a", &["gen.js"], &[])]).is_empty());
    // Without the word of the recorder it is a read like any other.
    assert!(
        t.own(&t.launch(), &[row("a", &names, &["gen"], &[])])
            .is_empty()
    );
}

#[test]
fn a_failed_pass_leaves_no_knowledge() {
    let mut t = Tree::new("failed", "", &["a"]);
    t.launch();
    fs::rename(t.root().join(".git"), t.dir.join("git")).unwrap();
    assert!(t.pass(200).is_err());
    assert!(t.listing.launch(&mut t.watch).is_none());
    fs::rename(t.dir.join("git"), t.root().join(".git")).unwrap();
    t.pass(400).unwrap();
    t.pass(800).unwrap();
    t.launch();
}

/// A folder that git ignores may have fewer entries than one of the project's own files
/// (032-1423), and one that is too large leaves enough to the others.
#[test]
fn a_directory_too_costly_to_read_at_launch_proves_nothing() {
    let new = [row("a", &[], &[], &["d.x/new", "src/new", "new", "b/new"])];
    let files: Vec<_> = (0..ENTRIES)
        .flat_map(|i| [format!("d.x/{i}"), format!("src/{i}")])
        .collect();
    let files: Vec<_> = files.iter().map(String::as_str).collect();
    let t = Tree::new("wide", "*.x/\n", &files);
    put(&t.root(), "b/f");
    let launch = |total| t.listing.read_launch(total, None).unwrap().unwrap();
    let all = ["a b/new", "a d.x/new", "a new", "a src/new"];
    assert_eq!(t.own(&launch(TOTAL), &new), all);
    put(&t.root(), "d.x/one-more");
    put(&t.root(), "src/one-more");
    let small = ["a b/new", "a new", "a src/new"];
    assert_eq!(t.own(&launch(TOTAL), &new), small);
    // Now more than half of what there is for all.
    for i in 0..ENTRIES {
        put(&t.root(), &format!("src/more-{i}"));
    }
    assert_eq!(t.own(&launch(4 * ENTRIES), &new), ["a b/new", "a new"]);
    // The four names of the root, then nothing below them.
    assert_eq!(t.own(&launch(4), &new), ["a new"]);
    assert!(t.own(&launch(3), &new).is_empty());
}

#[test]
fn only_a_name_proved_gone_is_gone() {
    let t = Tree::new("gone", "", &["a", "src/f"]);
    let new = row("a", &[], &[], &["made/deep/f", "src/deep/f", "f"]);
    let own = t.scratch(&t.launch(), &[new]);
    let tops = &own.files[&TestFileRef::new("", "a")];
    for (p, top) in [
        ("made/deep/f", "made"),
        ("src/deep/f", "src/deep"),
        ("f", "f"),
    ] {
        assert_eq!(tops[p].top, Path::new(top));
        assert!(gone(&t.root(), &tops[p].top));
        // The directory alone, without the file.
        fs::create_dir(t.root().join(top)).unwrap();
        assert!(!gone(&t.root(), &tops[p].top));
    }
    assert!(!gone(&t.dir.join("no-such-root"), Path::new("f")));
}

/// Rule B is for untracked files only, and git still tracks a deleted one.
#[test]
fn a_tracked_file_that_is_deleted_at_launch_is_no_scratch() {
    let mut t = Tree::new("deleted", "", &["a", "src/One", "gen/f"]);
    git(&t.root(), &["add", "-A"]);
    fs::remove_file(t.root().join("src/One")).unwrap();
    fs::remove_dir_all(t.root().join("gen")).unwrap();
    t.pass(200).unwrap();
    let new = row(
        "a",
        &[],
        &[],
        &["src/One", "src/one", "gen", "gen/f", "src/new"],
    );
    assert_eq!(t.own(&t.launch(), &[new]), ["a src/new"]);
}

/// 032-1013. A disk can take the two for one name. The one that stood at launch
/// goes, and no event tells of a name that comes.
#[cfg(target_os = "linux")]
#[test]
fn a_name_like_one_that_stood_at_launch_is_not_said_to_be_missing() {
    let mut t = Tree::new("alike", "box/\n", &["a", "box/\u{17f}.json", "src/f"]);
    let names = ["box/s.json", "src/s.json"];
    let rows = [row("a", &names, &[], &[])];
    for left in [&names[1..], &names[..]] {
        let mut launch = t.listing.launch(&mut t.watch).unwrap();
        let _ = fs::remove_file(t.root().join("box/\u{17f}.json"));
        launch.watched(&t.ledger, &rows, &mut t.watch);
        let never = launch.never(names.into_iter());
        assert_eq!(never, left.iter().copied().collect());
    }
}

/// The same outside module in two reports does not make the other project's
/// misses our own. Nor can a suffix, a link or an external root do so.
#[test]
fn a_remote_miss_needs_the_exact_project_root() {
    let mut t = Tree::new("project-root", "", &["app/a", "other/b"]);
    std::os::unix::fs::symlink("app", t.root().join("link")).unwrap();
    t.pass(1).unwrap();
    let launch = t.listing.launch_there(&t.ledger, t.ledger.epoch()).unwrap();
    for (root, path, expected) in [
        ("app", "app/tmp/x.mjs", true),
        ("other", "app/tmp/x.mjs", false),
        ("app", "app/nested/tmp/x.mjs", false),
        ("app", "tmp/x.mjs", false),
        ("link", "link/tmp/x.mjs", false),
        ("../app", "app/tmp/x.mjs", false),
        ("/app", "app/tmp/x.mjs", false),
    ] {
        let file = TestFileRef::new("test", "app/a");
        let row = object! {
            "testFile"=>file.json(), "paths"=>array![path], "absent"=>array![path],
            "outside"=>array!["/tmp/x.mjs"], "directories"=>array![]
        };
        let scratch = t
            .listing
            .scratch(&t.ledger, &launch, &[row], true, |_| (false, Some(root)))
            .unwrap();
        assert_eq!(scratch.files.contains_key(&file), expected, "{root} {path}");
    }
}

#[test]
fn a_guest_launch_holds_only_proven_views_of_its_own_epoch() {
    let mut t = Tree::new(
        "guest-views",
        "ignored/\n",
        &["src/f", "ignored/f", "later/f"],
    );
    std::os::unix::fs::symlink("src", t.root().join("linked")).unwrap();
    for name in ["src/", "ignored/", "linked/", "gone/"] {
        t.listing.name(&mut t.ledger, name).unwrap();
    }
    t.pass(1).unwrap();
    let epoch = t.ledger.epoch();
    let launch = t.listing.launch_there(&t.ledger, epoch).unwrap();
    t.listing.name(&mut t.ledger, "later/").unwrap();
    t.pass(2).unwrap();
    let delayed = t.listing.launch_there(&t.ledger, epoch).unwrap();
    for name in ["src", "ignored", "linked", "gone", "later"] {
        let id = t.ledger.paths().lookup(name.as_bytes()).unwrap();
        let hash = t.listing.hash(&t.ledger, &format!("{name}/")).unwrap_or("");
        assert_eq!(launch.held(id, hash), name == "src", "{name}");
        assert!(!launch.held(id, "different"));
        assert!(!delayed.held(id, hash));
    }
}

#[cfg(target_os = "linux")]
#[test]
fn a_settled_view_saves_both_descents_but_a_same_tick_or_lost_watch_does_not() {
    use crate::listing::views::OBSERVATIONS;
    use squeal_watch::Loss;
    use std::os::unix::fs::MetadataExt;

    let mut t = Tree::new("view-reads", "", &["src/sub/input"]);
    t.listing.name(&mut t.ledger, "src/sub/").unwrap();
    let dir = t.root().join("src/sub");
    let meta = fs::metadata(&dir).unwrap();
    let tick = meta.ctime() * 1_000 + meta.ctime_nsec() / 1_000_000;
    let later = tick + 10_000;
    let mut measure = |at, lost| {
        let batch = Batch {
            paths: vec![],
            reconcile: true,
            lost,
        };
        let start = OBSERVATIONS.get();
        let pass = t
            .listing
            .stage(&mut t.ledger, &mut t.watch, &batch, 1, at)
            .unwrap();
        t.listing.accept(&mut t.ledger, pass).unwrap();
        OBSERVATIONS.get() - start
    };
    // Even when the next pass is much later, a read in the very tick of
    // the change cannot prove it saw the last entry of that tick.
    measure(tick, None);
    let racy = measure(later, None);
    let settled = measure(later, None);
    let lost = measure(later, Some(Loss::Dropped));
    assert_eq!(racy, 1, "same tick must read");
    assert_eq!(lost, 1, "loss must read");
    let trusted = Root::open(&t.root()).unwrap().trusts_times() && meta.ctime_nsec() != 0;
    assert_eq!(settled, usize::from(!trusted), "directory still reopened");
}

#[test]
fn a_peer_reconcile_only_stages_files_that_need_a_read() -> io::Result<()> {
    use crate::revision::CANDIDATES;
    let mut t = Tree::new("restage", "", &["a", "b"]);
    // The first pass at zero left racy reads. Settle them before a peer's
    // report calls for another full reconciliation without any local edit.
    let batch = Batch {
        paths: vec![],
        reconcile: true,
        lost: None,
    };
    for (edit, expected) in [(false, 3), (false, 0), (true, 1)] {
        if edit {
            fs::write(t.root().join("b"), "changed")?;
        }
        CANDIDATES.set(0);
        let pass = t
            .listing
            .stage(&mut t.ledger, &mut t.watch, &batch, 100, i64::MAX / 2)?;
        assert_eq!(CANDIDATES.get(), expected);
        assert_eq!(pass.revision().updates().len(), expected);
        assert_eq!(pass.revision().changes().len(), usize::from(edit));
        t.listing.accept(&mut t.ledger, pass)?;
    }
    Ok(())
}

#[test]
fn a_verified_rewrite_needs_a_local_ignored_unclaimed_directory() {
    let t = Tree::new("verified", "tmp/\n", &["tmp/nested/old", "a", "b"]);
    let mut launch = t.launch();
    let dir = "tmp/nested/s-random";
    let path = "tmp/nested/s-random/out";
    let verified = |file: &str| {
        let plain = row(file, &[], &[], &[dir, path]);
        let mut fields = plain.as_object().unwrap().clone();
        fields.insert("verifiedScratch", array![dir, path]);
        Value::Object(fields)
    };
    let a = verified("a");
    let check = |launch: &Launch| t.own(launch, std::slice::from_ref(&a));
    assert!(
        t.own(&launch, &[row("a", &[], &[], &[dir, path])])
            .is_empty()
    );
    assert_eq!(check(&launch), [format!("a {dir}"), format!("a {path}")]);
    assert!(t.own(&launch, &[a.clone(), verified("b")]).is_empty());
    let guest = t.listing.launch_there(&t.ledger, t.ledger.epoch()).unwrap();
    assert!(check(&guest).is_empty());
    let overlap = t.scratch(&launch, &[verified("b")]);
    launch.share(&overlap);
    assert!(check(&launch).is_empty());
}

/// 032-1424. Nobody looks into a folder below an ignored one before a run, and the
/// run leaves what it made there.
#[test]
fn a_folder_with_a_random_name_is_new_in_any_folder_that_the_run_did_not_make() {
    let t = Tree::new(
        "by-chance",
        "tmp/\n",
        &["tmp/nested/old", "tmp/nested/deep/old", "a"],
    );
    std::thread::sleep(std::time::Duration::from_millis(100));
    let launch = t.launch();
    let of = |dir: &str, made: &[&str], random: bool, unshown: bool| {
        let (path, none) = (format!("{dir}/t-Ab/out"), format!("{dir}/t-Ab/none"));
        put(&t.root(), &path);
        let row = row("a", &[&none], &[dir], &[&path]);
        let mut fields = row.as_object().unwrap().clone();
        let names = |all: &[&str]| all.iter().map(|&p| Value::from(p)).collect::<Vec<_>>();
        let named = format!("{dir}/t-Ab");
        fields.insert("made", names(made));
        let temporary = random.then_some(named.as_str());
        fields.insert("temporary", names(temporary.as_slice()));
        if unshown {
            fields.insert("unshown", Value::from(true));
        }
        let scratch = t.scratch(&launch, &[Value::Object(fields)]);
        let own = scratch.files.into_values().flatten();
        let own = own.inspect(|(_, own)| {
            // No run makes the folder where the one around it is missing.
            assert!(!own.may_stay || own.input.as_deref() == Some(dir));
        });
        let mut own: Vec<_> = own.map(|(p, own)| (p, own.top, own.may_stay)).collect();
        own.sort();
        own.into_iter()
            .map(|(p, top, stays)| (p == none, top.to_str().unwrap().to_owned(), stays))
            .collect::<Vec<_>>()
    };
    let all = |top: &str, stays| {
        vec![
            (true, top.to_owned(), stays),
            (false, top.to_owned(), stays),
        ]
    };
    assert_eq!(of("tmp", &[], true, true), all("tmp/t-Ab", true));
    // No launch looks there, but what `tmp/nested` has is older than this one.
    assert_eq!(
        of("tmp/nested/deep", &[], true, true),
        all("tmp/nested/deep/t-Ab", true)
    );
    assert_eq!(
        of("tmp/nested", &[], true, true),
        all("tmp/nested/t-Ab", true)
    );
    // Now it has changed.
    assert_eq!(of("tmp/nested/deep", &[], true, true), []);
    // The run may have listed the folder that it is in.
    assert_eq!(of("tmp/nested", &[], true, false), []);
    assert_eq!(of("tmp", &[], true, false), all("tmp/t-Ab", false));
    // The name alone says nothing, nor does it of a folder that is new as well, whether or
    // not the row says so.
    assert_eq!(of("tmp/nested", &[], false, true), []);
    assert_eq!(of("tmp/nested/new", &["tmp/nested/new"], true, true), []);
    assert_eq!(of("tmp/nested/more", &[], true, true), []);
    assert_eq!(
        of("tmp/new", &["tmp/new"], true, true),
        all("tmp/new", false)
    );
}

/// 032-1220. Of a run on another machine only a random part says who made a name.
#[test]
fn only_a_name_that_a_guest_run_made_up_is_its_own() {
    let t = Tree::new(
        "guest-random",
        ".tmp/\n",
        &["a", "b", "src/f", "fix/.tmp/kept", "fix/x"],
    );
    let guest = t.listing.launch_there(&t.ledger, t.ledger.epoch()).unwrap();
    let of = |file: &str, paths: &[&str], rewritten: &[&str], random: &[&str]| {
        let row = row(file, paths, &["src/.tmp", "fix/.tmp"], rewritten);
        let mut fields = row.as_object().unwrap().clone();
        let random = random.iter().map(|&p| Value::from(p)).collect::<Vec<_>>();
        fields.insert("temporary", random);
        Value::Object(fields)
    };
    let dir = "src/.tmp/s-1f2e3d4c";
    let names = ["src/.tmp/s-1f2e3d4c/none", "src/.tmp/fixed/none"];
    let a = of(
        "a",
        &names,
        &["src/.tmp/s-1f2e3d4c/out", "src/.tmp/out"],
        &[dir],
    );
    let own = t.scratch(&guest, std::slice::from_ref(&a));
    let own = &own.files[&TestFileRef::new("", "a")];
    let mut inputs: Vec<_> = own
        .iter()
        .map(|(p, o)| (&**p, o.input.as_deref()))
        .collect();
    inputs.sort();
    // What nothing has above the random part stays an input.
    let above = Some("src/.tmp");
    assert_eq!(
        inputs,
        [
            ("src/.tmp/s-1f2e3d4c/none", above),
            ("src/.tmp/s-1f2e3d4c/out", above)
        ]
    );
    assert!(own.values().all(|o| !o.may_stay && !o.missed && !o.asked));

    // The same names without the word of the recorder: another process or an
    // earlier run made them.
    assert!(
        t.own(&guest, &[of("a", &names, &[names[0]], &[])])
            .is_empty()
    );
    // Another file looked for one of them: that one is an input of both.
    let b = of("b", &names[..1], &[], &[]);
    let own = t.own(&guest, &[a.clone(), b]);
    assert_eq!(own, ["a src/.tmp/s-1f2e3d4c/out"]);
    assert!(
        t.own(
            &guest,
            &[a, of("b", &names, &["src/.tmp/s-1f2e3d4c/out"], &[dir])]
        )
        .is_empty()
    );
    // Git does not ignore it.
    let seen = of("a", &["src/s-1f2e3d4c/none"], &[], &["src/s-1f2e3d4c"]);
    assert!(t.own(&guest, &[seen]).is_empty());
}

/// 032-1308. A folder that its own `mkdir` made new is as good, by any name, but
/// another run can find that name again.
#[test]
fn a_folder_that_a_guest_run_made_new_is_its_own_and_stays_an_input() {
    let t = Tree::new("guest-made", ".tmp/\n", &["a", "b", "src/f"]);
    let there = || t.listing.launch_there(&t.ledger, t.ledger.epoch()).unwrap();
    let names = [
        "src/.tmp/out/none",
        "src/.tmp/out/x/none",
        "src/.tmp/old/none",
    ];
    let of = |file: &str, made: &[&str]| {
        let wrote = ["src/.tmp/out", "src/.tmp/out/f", "src/.tmp/g"];
        let row = row(file, &names, &["src/.tmp"], &wrote);
        let mut fields = row.as_object().unwrap().clone();
        let made = made.iter().map(|&p| Value::from(p)).collect::<Vec<_>>();
        fields.insert("made", made);
        Value::Object(fields)
    };
    let a = of("a", &["src/.tmp/out"]);
    let own = t.scratch(&there(), std::slice::from_ref(&a));
    let own = &own.files[&TestFileRef::new("", "a")];
    let mut inputs: Vec<_> = own
        .iter()
        .map(|(p, o)| (&**p, o.input.as_deref()))
        .collect();
    inputs.sort();
    assert_eq!(
        inputs,
        [
            ("src/.tmp/out", None),
            ("src/.tmp/out/f", None),
            ("src/.tmp/out/none", Some("src/.tmp/out")),
            ("src/.tmp/out/x/none", Some("src/.tmp/out/x")),
        ]
    );
    assert!(own.values().all(|o| !o.may_stay && !o.missed && !o.asked));
    // An older recorder does not say it.
    assert!(t.own(&there(), &[of("a", &[])]).is_empty());
    // Git does not ignore it: a run that leaves it changes the project.
    let open = row("a", &["new/none"], &["new"], &[]);
    let mut fields = open.as_object().unwrap().clone();
    fields.insert("made", array!["new"]);
    assert!(t.own(&there(), &[Value::Object(fields)]).is_empty());
    // Another run there wrote in the folder meanwhile, which it did not make. Only
    // that folder is in doubt.
    let mut beside = there();
    beside.share(&t.scratch(&there(), &[of("b", &[])]));
    assert!(t.own(&beside, std::slice::from_ref(&a)).is_empty());
    let mut fields = row("a", &["src/.tmp/new/none"], &["src/.tmp"], &[])
        .as_object()
        .unwrap()
        .clone();
    fields.insert("made", array!["src/.tmp/new"]);
    let new = [Value::Object(fields)];
    assert_eq!(t.own(&beside, &new), ["a src/.tmp/new/none"]);
    // It says nothing to a run here, nor what a run here wrote to one there.
    let mut here = t.launch();
    here.share(&t.scratch(&there(), std::slice::from_ref(&a)));
    let b = row("b", &[], &[], &["src/.tmp/out", "src/.tmp/out/f"]);
    let left = ["b src/.tmp/out", "b src/.tmp/out/f"];
    assert_eq!(t.own(&here, &[b]), left);
}

/// What it wrote is on the other machine's disk. A run here that makes the same
/// folder beside it keeps the folder as its own.
#[test]
fn a_guests_own_name_takes_none_from_a_run_here() {
    let t = Tree::new("guest-beside", ".tmp/\n", &["a", "b", "src/f"]);
    let mut here = t.launch();
    let mut there = t.listing.launch_there(&t.ledger, t.ledger.epoch()).unwrap();
    let made_up = |file: &str, dir: &str| {
        let name = format!("{dir}/none");
        let row = row(file, &[&name], &["src/.tmp"], &[]);
        let mut fields = row.as_object().unwrap().clone();
        fields.insert("temporary", array![dir]);
        Value::Object(fields)
    };
    let guest = t.scratch(&there, &[made_up("a", "src/.tmp/s-1f2e3d4c")]);
    assert_eq!(guest.files.len(), 1);
    here.share(&guest);
    let b = row("b", &[], &["src/.tmp"], &["src/.tmp", "src/.tmp/out"]);
    assert_eq!(t.own(&here, &[b]), ["b src/.tmp", "b src/.tmp/out"]);
    // Nor from another run there, which made up its own.
    there.share(&guest);
    let own = t.own(&there, &[made_up("b", "src/.tmp/s-5a6b7c8d")]);
    assert_eq!(own, ["b src/.tmp/s-5a6b7c8d/none"]);
}

/// A file of the repository in such a folder is an input, whatever its name.
#[test]
fn a_tracked_file_in_an_ignored_folder_is_no_guests_own() {
    let mut t = Tree::new("guest-tracked", ".tmp/\n", &["a"]);
    let name = ".tmp/s-1f2e3d4c/data";
    put(&t.root(), name);
    git(&t.root(), &["add", "-f", name]);
    t.pass(400).unwrap();
    let guest = t.listing.launch_there(&t.ledger, t.ledger.epoch()).unwrap();
    let row = row("a", &[name, ".tmp/s-1f2e3d4c/other"], &[".tmp"], &[]);
    let mut fields = row.as_object().unwrap().clone();
    fields.insert("temporary", array![".tmp/s-1f2e3d4c"]);
    assert_eq!(
        t.own(&guest, &[Value::Object(fields)]),
        ["a .tmp/s-1f2e3d4c/other"]
    );
}

#[test]
fn a_verified_output_may_stay_only_as_an_ignored_regular_file() {
    let t = Tree::new(
        "fixed",
        "tmp/\n",
        &["tmp/nested/out", "tmp/nested/linked", "a"],
    );
    let launch = t.launch();
    fs::hard_link(t.root().join("tmp/nested/linked"), t.root().join("alias")).unwrap();
    put(&t.root(), "new");
    let names = array!["tmp/nested/out", "tmp/nested/linked", "new"];
    let row = object! {
        "testFile"=>TestFileRef::new("", "a").json(), "paths"=>array![],
        "directories"=>array![], "rewritten"=>names.clone(), "verifiedScratch"=>names
    };
    for (local, loads) in [(true, false), (false, false), (true, true)] {
        let scratch = t
            .listing
            .scratch(
                &t.ledger,
                &launch,
                std::slice::from_ref(&row),
                local,
                |_| (loads, None),
            )
            .unwrap();
        let files = &scratch.files[&TestFileRef::new("", "a")];
        assert!(!files["new"].may_stay);
        assert!(!files.contains_key("tmp/nested/linked"));
        assert_eq!(
            files.get("tmp/nested/out").is_some_and(|p| p.may_stay),
            local && !loads
        );
    }
}

mod missing;
