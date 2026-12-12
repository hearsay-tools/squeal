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
        let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!(
            "listing-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap()
        ));
        fs::create_dir(&root).unwrap();
        let r = Self(root);
        r.git(&["init", "-q"]);
        r
    }
    fn git(&self, args: &[&str]) {
        let output = Command::new("/usr/bin/git")
            .current_dir(&self.0)
            .env_clear()
            .env("HOME", &self.0)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["-c", "user.name=test", "-c", "user.email=test@example.org"])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?} {output:?}");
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
