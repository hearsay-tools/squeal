//! Review probe: a path appears at a named moment of a pass; then the warm
//! engine, driven by its own watch, must say what a cold engine says.
use super::*;
use crate::{probe, revision::Content};
use std::{
    os::unix::fs::symlink,
    path::Path,
    time::{Instant, SystemTime, UNIX_EPOCH},
};

const PATHS: &[&str] = &[
    "src/.tmp/0/pkg/entry.ts",
    "src/.tmp/1/pkg/entry.ts",
    "src/.tmp/2/pkg/entry.ts",
    "src/never/x.ts",
    "src/file/inner.ts",
    "gone/0.ts",
    "gone/1.ts",
    "node_modules/pkg/index.js",
    "node_modules/pkg/lib/a.js",
    "node_modules/old/index.js",
    "node_modules/old/lib/a.js",
    "node_modules/old/lib/b.js",
    "packages/app/node_modules/dep/index.js",
    "packages/app/node_modules/dep/lib/b.js",
    "cased/Dir/a.ts",
    "cased/dir/a.ts",
];
const CASES: &[&str] = &[
    "appear", "plain", "renamed", "symlink", "case", "mounted", "package", "replaced", "patched",
    "swapped", "nested", "turned", "repository",
];
type Res<T> = io::Result<T>;
// A Mac tells of a change later.
const QUIET: u64 = if cfg!(target_os = "macos") { 1500 } else { 400 };

fn put(root: &Path, name: &str, text: &str) -> Res<()> {
    let path = root.join(name);
    fs::create_dir_all(path.parent().unwrap())?;
    fs::write(path, text)
}

fn setup(root: &Path, stage: &Path) -> Res<()> {
    put(root, ".gitignore", ".tmp/\nnode_modules/\ncased/\nelsewhere/\n")?;
    for (name, text) in [
        ("src/keep", "k"),
        ("src/file", "a file"),
        ("packages/app/keep", "k"),
        ("cased/dir/a.ts", "a"),
        ("node_modules/old/package.json", r#"{"name":"old","version":"1.0.0"}"#),
        ("node_modules/old/index.js", "1"),
        ("node_modules/.package-lock.json", r#"{"lockfileVersion":3,"packages":{"node_modules/old":{"version":"1.0.0"}}}"#),
        ("elsewhere/0/pkg/entry.ts", "e0"),
        ("elsewhere/1/pkg/entry.ts", "e1"),
    ] {
        put(root, name, text)?;
    }
    for (name, text) in [
        ("tmp/0/pkg/entry.ts", "0"),
        ("tmp/1/pkg/entry.ts", "1"),
        ("tmp/2/pkg/entry.ts", "2"),
        ("src2/keep", "k"),
        ("src2/file", "a file"),
        ("src2/.tmp/1/pkg/entry.ts", "mounted"),
        ("pkg/package.json", r#"{"name":"pkg","version":"1.0.0"}"#),
        ("pkg/index.js", "pkg"),
        ("pkg/lib/a.js", "a"),
        ("old2/package.json", r#"{"name":"old","version":"2.0.0"}"#),
        ("old2/index.js", "2"),
        ("old2/lib/b.js", "b2"),
        ("nm/old/package.json", r#"{"name":"old","version":"3.0.0"}"#),
        ("nm/old/index.js", "3"),
        ("nm/.package-lock.json", r#"{"lockfileVersion":3,"packages":{"node_modules/old":{"version":"3.0.0"}}}"#),
        ("nm/pkg/lib/a.js", "swapped"),
        ("dep/index.js", "dep"),
        ("dep/lib/b.js", "dep b"),
    ] {
        put(stage, name, text)?;
    }
    Ok(())
}

fn change(case: &str, root: &Path, stage: &Path) -> Res<()> {
    let modules = root.join("node_modules");
    match case {
        "appear" => {
            put(root, "src/.tmp/1/pkg/entry.ts", "one")?;
            put(root, "src/.tmp/0/pkg/entry.ts", "zero")
        }
        "plain" => put(root, "gone/1.ts", "one"),
        "renamed" => fs::rename(stage.join("tmp"), root.join("src/.tmp")),
        "symlink" => symlink("../elsewhere", root.join("src/.tmp")),
        "case" => fs::rename(root.join("cased/dir"), root.join("cased/Dir")),
        "mounted" => {
            fs::rename(root.join("src"), stage.join("src-old"))?;
            fs::rename(stage.join("src2"), root.join("src"))
        }
        "package" => {
            fs::rename(stage.join("pkg"), modules.join("pkg"))?;
            put(root, "node_modules/.package-lock.json", r#"{"lockfileVersion":3,"packages":{"node_modules/old":{"version":"1.0.0"},"node_modules/pkg":{"version":"1.0.0"}}}"#)
        }
        "replaced" => {
            fs::rename(modules.join("old"), stage.join("old1"))?;
            fs::rename(stage.join("old2"), modules.join("old"))?;
            put(root, "node_modules/.package-lock.json", r#"{"lockfileVersion":3,"packages":{"node_modules/old":{"version":"2.0.0"}}}"#)
        }
        "patched" => {
            put(root, "node_modules/old/lib/a.js", "patched")?;
            put(root, "patches/old+1.0.0.patch", "a patch")?;
            put(root, "node_modules/old/index.js", "patched")
        }
        "swapped" => {
            fs::rename(&modules, stage.join("nm-old"))?;
            fs::rename(stage.join("nm"), &modules)
        }
        "nested" => {
            fs::create_dir(root.join("packages/app/node_modules"))?;
            fs::rename(stage.join("dep"), root.join("packages/app/node_modules/dep"))
        }
        "turned" => {
            fs::remove_file(root.join("src/file"))?;
            put(root, "src/file/inner.ts", "inner")
        }
        "repository" => {
            put(root, "src/.tmp/.git/HEAD", "ref: refs/heads/main\n")?;
            put(root, "src/.tmp/2/pkg/entry.ts", "in a repository")
        }
        other => panic!("{other}"),
    }
}

/// The first input of the key step after which the change comes.
fn trigger(case: &str) -> &'static str {
    match case {
        "plain" => "gone/0.ts",
        _ => "src/.tmp/0/pkg/entry.ts",
    }
}

struct Engine {
    keys: Keying,
    ledger: Ledger,
    listing: Listing,
    watch: Watch,
    start: Instant,
    errors: Vec<String>,
    passes: usize,
}
impl Engine {
    fn new(env: &WorktreeEnv) -> Res<Self> {
        let ledger = Ledger::default();
        let listing = Listing::new(env, Duration::from_secs(20))?;
        let watch = Watch::start(env.root(), listing.watch_spec(&ledger)?, 0)?;
        Ok(Self {
            keys: Keying::default(),
            ledger,
            listing,
            watch,
            start: Instant::now(),
            errors: vec![],
            passes: 0,
        })
    }
    fn now(&self) -> u64 {
        self.start.elapsed().as_millis() as u64
    }
    fn turn(&mut self, batch: &Batch, read: &Observation<'_>) -> Res<Option<Index>> {
        self.passes += 1;
        let now = self.now();
        let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_millis() as i64;
        let (listing, ledger) = (&mut self.listing, &mut self.ledger);
        let pass = listing.stage_attached(ledger, &mut self.watch, batch, now, at)?;
        listing.accept(ledger, pass)?;
        probe::at("accepted");
        self.keys.refresh(ledger, listing, read)
    }
    /// `force`: begin with a whole look. Then only what the watch brings, or
    /// what a refused pass asks for, until it is quiet.
    fn settle(&mut self, read: &Observation<'_>, mut force: bool, quiet: u64) -> Index {
        let (start, mut last) = (Instant::now(), Instant::now());
        let mut index = None;
        loop {
            assert!(start.elapsed() < Duration::from_secs(20), "{:?}", self.errors);
            let batch = if force {
                Some(Batch { paths: vec![], lost: None, reconcile: true })
            } else {
                let now = self.now();
                self.watch.drain(now)
            };
            if let Some(batch) = batch {
                last = Instant::now();
                match self.turn(&batch, read) {
                    Ok(Some(i)) => (index, force) = (Some(i), false),
                    Ok(None) => (index, force) = (None, true),
                    Err(e) => {
                        self.errors.push(format!("{:?}: {e}", e.kind()));
                        (index, force) = (None, true);
                        std::thread::sleep(Duration::from_millis(20));
                    }
                }
            } else if last.elapsed() > Duration::from_millis(quiet) {
                match index {
                    Some(index) => return index,
                    None => force = true,
                }
            } else {
                std::thread::sleep(Duration::from_millis(5));
            }
        }
    }
    fn says(&self, index: &Index, file: &TestFileRef) -> String {
        let key = index.get(&self.ledger, file).unwrap();
        let mut text = format!("{:?} outside={:?}\n", key.key, key.outside);
        text += &format!("{:?}\n", key.closure_paths(&self.ledger).unwrap());
        for p in PATHS {
            // Installed files are no inputs by name. The install record is.
            let hash = match self.ledger.paths().lookup(p.as_bytes()) {
                None => "no input",
                Some(id) => match self.ledger.hash(id) {
                    Content::Unknown => "unknown",
                    Content::Absent => "absent",
                    Content::Present(h) => h,
                },
            };
            text += &format!("{p} {hash}\n");
        }
        text
    }
}

fn compare(
    engine: &mut Engine,
    index: Index,
    env: &WorktreeEnv,
    read: &Observation<'_>,
    label: &str,
    bad: &mut Vec<String>,
) -> Res<String> {
    let file = &read.closures[0].test_file;
    let warm = engine.says(&index, file);
    let mut fresh = Engine::new(env)?;
    let index = fresh.settle(read, true, 0);
    let cold = fresh.says(&index, file);
    drop(fresh);
    let mut said = "same";
    if warm != cold {
        let index = engine.settle(read, true, 100);
        said = if engine.says(&index, file) == cold { "LATE" } else { "WRONG" };
        bad.push(format!("{label} {said}\nwarm {warm}cold {cold}"));
    }
    let errors = std::mem::take(&mut engine.errors);
    println!(
        "R1202 {label} {said} passes={} refused={} {:?}",
        std::mem::take(&mut engine.passes),
        errors.len(),
        errors.first()
    );
    Ok(cold)
}

fn moment(at: &str) -> Res<()> {
    let mut bad = vec![];
    for case in CASES {
        fixture(&format!("r-{at}-{case}"), |root, _, _, _, read| {
            probe::reset();
            let tmp = root.parent().unwrap();
            let stage = tmp.join("stage");
            fs::create_dir(&stage)?;
            setup(root, &stage)?;
            let env = Arc::new(WorktreeEnv::new(
                root.into(),
                tmp.into(),
                tmp.into(),
                "/usr/bin/git".into(),
                None,
                Default::default(),
            )?);
            let closure = Closure {
                test_file: read.closures[0].test_file.clone(),
                paths: PATHS.iter().map(|p| Arc::from(*p)).collect(),
                imports: None,
                globs: None,
                own_walk: true,
                packages: None,
            };
            let read = Observation { closures: std::slice::from_ref(&closure), ..read };
            let mut engine = Engine::new(&env)?;
            engine.settle(&read, true, 150);
            let index = engine.settle(&read, true, 150);
            let label = format!("{at} {case}");
            let first = compare(&mut engine, index, &env, &read, &format!("{label} 0"), &mut bad)?;
            let point = match at {
                "keys" => format!("keys:{}", trigger(case)),
                _ => at.to_owned(),
            };
            if at == "before" {
                change(case, root, &stage)?;
            } else {
                let (case, root, stage) = (case.to_string(), root.to_owned(), stage.clone());
                probe::arm(&point, move || change(&case, &root, &stage).unwrap());
            }
            let index = engine.settle(&read, at != "before", QUIET);
            assert!(!probe::armed(), "{label}: the moment never came");
            let second = compare(&mut engine, index, &env, &read, &format!("{label} 1"), &mut bad)?;
            // A link leads to nothing that is read; a Mac opens either case.
            if !["symlink", "case", "nested"].contains(case) {
                assert_ne!(first, second, "{label} changes nothing");
            }
            // It goes, and comes again.
            let dir = root.join("src/.tmp");
            if dir.is_symlink() {
                fs::remove_file(&dir)?;
            } else if dir.exists() {
                fs::remove_dir_all(&dir)?;
            }
            for dir in ["gone", "node_modules/pkg", "packages/app/node_modules"] {
                if root.join(dir).exists() {
                    fs::remove_dir_all(root.join(dir))?;
                }
            }
            let index = engine.settle(&read, false, QUIET);
            compare(&mut engine, index, &env, &read, &format!("{label} 2"), &mut bad)?;
            put(root, "src/.tmp/2/pkg/entry.ts", "again")?;
            put(root, "gone/0.ts", "again")?;
            put(root, "node_modules/pkg/index.js", "again")?;
            let index = engine.settle(&read, false, QUIET);
            compare(&mut engine, index, &env, &read, &format!("{label} 3"), &mut bad)?;
            Ok(())
        })?;
    }
    assert!(bad.is_empty(), "R1202-BAD {}\n{}", bad.len(), bad.join("\n"));
    Ok(())
}

#[test]
fn before() -> Res<()> { moment("before") }
#[test]
fn selected() -> Res<()> { moment("selected") }
#[test]
fn looked() -> Res<()> { moment("looked") }
#[test]
fn confirmed() -> Res<()> { moment("confirmed") }
#[test]
fn verified() -> Res<()> { moment("verified") }
#[test]
fn accepted() -> Res<()> { moment("accepted") }
#[test]
fn keys() -> Res<()> { moment("keys") }
