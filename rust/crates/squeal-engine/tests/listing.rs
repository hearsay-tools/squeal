use squeal_engine::{
    listing::{Listing, Pass},
    revision::{Content, Ledger, Trigger},
};
use squeal_keys::files::{ObjectFormat, blob_hash};
use squeal_watch::{Batch, Watch};
use squeal_worktree::WorktreeEnv;
use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};

struct Repo(PathBuf);
impl Repo {
    fn new() -> Self {
        Self::new_named("repo")
    }
    fn new_named(label: &str) -> Self {
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "listing-{label}-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&root).unwrap();
        let r = Self(root);
        r.git(&["init", "-q"]);
        r
    }
    fn git(&self, args: &[&str]) {
        let output = self.run(args);
        assert!(output.status.success(), "{args:?} {output:?}");
    }
    fn run(&self, args: &[&str]) -> std::process::Output {
        Command::new("/usr/bin/git")
            .current_dir(&self.0)
            .env_clear()
            .env("HOME", &self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.org"])
            .args(args)
            .output()
            .unwrap()
    }
    fn write(&self, path: impl AsRef<Path>, data: &str) {
        let file = self.0.join(path);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, data).unwrap();
    }
    fn start(&self, ledger: Ledger) -> io::Result<Engine> {
        let env = WorktreeEnv::new(
            self.0.clone(),
            self.0.clone(),
            self.0.clone(),
            "/usr/bin/git".into(),
            None,
            [("GIT_CONFIG_NOSYSTEM".into(), "1".into())].into(),
        )?;
        let listing = Listing::new(&env, Duration::from_secs(5))?;
        let watch = Watch::start(&self.0, listing.watch_spec(&ledger)?, 0)?;
        Ok(Engine {
            ledger,
            listing,
            watch,
        })
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
struct Engine {
    ledger: Ledger,
    listing: Listing,
    watch: Watch,
}
impl Engine {
    fn stage(&mut self, batch: &Batch, now: u64) -> io::Result<Pass> {
        self.listing
            .stage(&mut self.ledger, &mut self.watch, batch, now, 1234)
    }
    fn apply(&mut self, pass: Pass) -> io::Result<()> {
        self.listing.accept(&mut self.ledger, pass)
    }
    fn start(&mut self) -> io::Result<()> {
        let batch = self.watch.drain(0).unwrap();
        let pass = self.stage(&batch, 0)?;
        assert_eq!(pass.revision().trigger(), Trigger::Start);
        self.apply(pass)
    }
    fn hash(&self, path: impl AsRef<[u8]>) -> Content<'_> {
        self.ledger
            .paths()
            .lookup(path.as_ref())
            .map_or(Content::Unknown, |id| self.ledger.hash(id))
    }
}
fn hints(paths: &[&str]) -> Batch {
    Batch {
        paths: paths.iter().map(PathBuf::from).collect(),
        reconcile: false,
        lost: None,
    }
}

#[test]
fn directory_hint_replaces_previous_descendants() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("src/nested/a", "a");
    repo.write("src/b", "b");
    repo.git(&["add", "."]);
    repo.git(&["commit", "-qm", "clean"]);
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    assert_eq!(e.ledger.number(), 0);
    assert!(!e.ledger.head().unwrap().dirty);
    fs::rename(repo.0.join("src"), repo.0.join("new"))?;
    repo.write("src/new/c", "c");
    let pass = e.stage(&hints(&["src", "new"]), 10)?;
    assert_eq!(pass.revision().changes().len(), 5);
    e.apply(pass)?;
    assert_eq!(e.hash("src/nested/a"), Content::Absent);
    assert_eq!(
        e.hash("new/b"),
        Content::Present(&blob_hash(b"b", ObjectFormat::Sha1))
    );
    fs::remove_dir_all(repo.0.join("new"))?;
    let pass = e.stage(&hints(&["new"]), 11)?;
    assert_eq!(pass.revision().changes().len(), 2);
    e.apply(pass)?;
    assert_eq!(e.hash("new/b"), Content::Absent);
    Ok(())
}

#[path = "listing/views.rs"]
mod views;

#[path = "listing/recovery.rs"]
mod recovery;

fn full() -> Batch {
    Batch {
        reconcile: true,
        ..hints(&[])
    }
}

#[test]
fn changed_ignores_nested_checkouts_and_exact_inputs() -> io::Result<()> {
    let repo = Repo::new();
    repo.write(".gitignore", "out/\n");
    repo.write("out/build", "ignored");
    repo.write("out/input", "extra");
    repo.write("sub/a", "a");
    repo.write("nested/a", "a");
    repo.git(&["add", "sub", "nested"]);
    repo.git(&["init", "-q", "nested"]);
    let mut e = repo.start(Ledger::default())?;
    let extra = e.ledger.intern(b"out/input")?;
    let missing = e.ledger.intern(b"out/missing")?;
    let nested = e.ledger.intern(b"nested/a")?;
    e.listing.set_extras(&[extra, missing, nested]);
    e.start()?;
    // Git does not describe a nested repository. An exact input there is read
    // as one that git ignores (032-880).
    assert!(matches!(e.hash("nested/a"), Content::Present(_)));
    assert_eq!(e.hash("out/build"), Content::Unknown);
    assert!(matches!(e.hash("out/input"), Content::Present(_)));
    assert_eq!(e.hash("out/missing"), Content::Absent);
    repo.write("out/input", "changed");
    let pass = e.stage(&hints(&["out"]), 20)?;
    assert_eq!(pass.revision().changes().len(), 1);
    assert!(pass.revision().changes()[0].ignored);
    e.apply(pass)?;
    repo.git(&["rm", "-qr", "--cached", "sub"]);
    repo.write(".gitignore", "sub/\n");
    let pass = e.stage(&hints(&[".gitignore"]), 30)?;
    e.apply(pass)?;
    assert!(matches!(e.hash("out/build"), Content::Present(_)));
    assert_eq!(e.hash("sub/a"), Content::Absent);
    repo.write(".gitignore", "sub/\nout/\n");
    let pass = e.stage(&full(), 40)?;
    e.apply(pass)?;
    assert_eq!(e.hash("out/build"), Content::Absent);
    fs::remove_file(repo.0.join("out/input"))?;
    let pass = e.stage(&hints(&["out/input"]), 50)?;
    assert!(pass.revision().changes()[0].ignored);
    e.apply(pass)?;
    assert_eq!(e.hash("out/input"), Content::Absent);
    Ok(())
}

#[test]
fn atomic_temp_is_held_across_start_full_and_hint_until_one_release() -> io::Result<()> {
    let repo = Repo::new();
    let tmp = "test.tmp.123.a";
    repo.write(tmp, "partial");
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    assert_eq!(e.hash(tmp), Content::Unknown);
    for (time, batch) in [(200, hints(&[tmp])), (4999, full())] {
        let pass = e.stage(&batch, time)?;
        assert!(pass.revision().changes().is_empty());
        e.apply(pass)?;
        assert_eq!(e.hash(tmp), Content::Unknown);
    }
    let expired = e.watch.drain(5000).unwrap();
    assert!(expired.paths.contains(&PathBuf::from(tmp)));
    let pass = e.stage(&expired, 5000)?;
    assert_eq!(pass.revision().changes().len(), 1);
    e.apply(pass)?;
    repo.write(tmp, "now-tracked");
    let pass = e.stage(&full(), 5100)?;
    assert_eq!(pass.revision().changes().len(), 1);
    e.apply(pass)?;
    Ok(())
}

#[test]
fn hard_link_rules_update_with_membership_and_disappearance() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("one", "a");
    fs::hard_link(repo.0.join("one"), repo.0.join("two"))?;
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    assert_eq!(e.listing.watch_spec(&e.ledger)?.hard_links.len(), 2);
    fs::remove_file(repo.0.join("two"))?;
    let pass = e.stage(&full(), 500)?;
    e.apply(pass)?;
    assert!(e.listing.watch_spec(&e.ledger)?.hard_links.is_empty());
    Ok(())
}

#[test]
#[ignore = "full-pass timing probe on a quiet host"]
fn unchanged_full_pass_cost() -> io::Result<()> {
    for size in [500, 2000] {
        let repo = Repo::new();
        for i in 0..size {
            repo.write(format!("src/file-{i}.ts"), "export const x=1");
            repo.write(
                format!("test/file-{i}.test.ts"),
                "import {x} from '../src/file';",
            );
        }
        repo.git(&["add", "."]);
        repo.git(&["commit", "-qm", "clean"]);
        let mut engine = repo.start(Ledger::default())?;
        engine.start()?;
        // First pass rehashes racy files. The next ones can trust matching
        // stats after the synthetic two-second window.
        let at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64
            + 3000;
        for i in 1..=4 {
            let start = std::time::Instant::now();
            let pass =
                engine
                    .listing
                    .stage(&mut engine.ledger, &mut engine.watch, &full(), i, at)?;
            eprintln!("{size} tests full pass {i}: {:?}", start.elapsed());
            assert!(pass.revision().changes().is_empty());
            engine.apply(pass)?;
        }
    }
    Ok(())
}

#[test]
fn accepted_membership_never_hides_untracked_or_status_invisible_edits() -> io::Result<()> {
    let repo = Repo::new();
    repo.write("tracked", "old");
    repo.git(&["add", "tracked"]);
    repo.git(&["commit", "-qm", "base"]);
    repo.git(&["update-index", "--assume-unchanged", "tracked"]);
    repo.write("untracked", "a");
    let mut e = repo.start(Ledger::default())?;
    e.start()?;
    repo.write("tracked", "changed");
    let pass = e.stage(&full(), 1)?;
    e.apply(pass)?;
    assert_eq!(
        e.hash("tracked"),
        Content::Present(&blob_hash(b"changed", ObjectFormat::Sha1))
    );
    fs::rename(repo.0.join("untracked"), repo.0.join("new"))?;
    let pass = e.stage(&full(), 2)?;
    e.apply(pass)?;
    assert_eq!(e.hash("untracked"), Content::Absent);
    assert!(matches!(e.hash("new"), Content::Present(_)));
    Ok(())
}

#[path = "listing/comparison.rs"]
mod comparison;

#[path = "listing/split.rs"]
mod split;
