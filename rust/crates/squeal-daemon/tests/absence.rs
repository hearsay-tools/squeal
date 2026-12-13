//! Missing-main evidence is a comparison, never a consumer pin.
use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{self, Absence, Facts, Key},
    launch::ServerGuard,
    scratch::Scratch,
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::Harness;
use squeal_store::{StoreKind::Main, layout};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::Path,
    process::Command,
    thread,
    time::{Duration, Instant},
};

#[test]
fn first_open_and_end_between_snapshots_invalidates_absence_after_reopen() {
    let dir = fixture();
    let before = Owner::open(dir.path());
    let prior = before.absence();
    drop(before);
    let middle = Owner::open(dir.path());
    assert!(middle.current(&prior));
    middle.write(|tx, key| {
        let pin = consumers::open_at_stop(tx, key, &facts())?.unwrap();
        assert!(pin.end(tx, 1)?);
        Ok(())
    });
    drop(middle);
    let after = Owner::open(dir.path());
    assert!(!after.current(&prior));
}

fn facts() -> Facts {
    Facts::new(1, Harness::Codex)
}

fn git(root: &Path, args: &[&str]) {
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git \"$@\"", "git"])
            .args(args)
            .env_clear()
            .env("GIT_NO_REPLACE_OBJECTS", "1")
            .env("PATH", "/usr/bin:/bin")
            .current_dir(root)
            .status()
            .unwrap()
            .success()
    );
}

fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    Scratch::initialize(&root).unwrap();
    dir
}

struct Owner {
    writers: Writers,
    scratch: Scratch,
    key: Key,
    _guard: ServerGuard,
}
impl Owner {
    fn open(path: &Path) -> Self {
        let root = path.canonicalize().unwrap();
        let scratch = Scratch::open(&root).unwrap();
        let guard = ServerGuard::acquire(&scratch).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let id = layout::worktree_id_of_real_path(root.to_str().unwrap());
        Self {
            writers,
            scratch,
            key: Key::new(&id, "session", "main").unwrap(),
            _guard: guard,
        }
    }
    fn absence(&self) -> Absence {
        snapshot(&self.scratch, Main, |tx| self.key.absence(tx))
            .unwrap()
            .unwrap()
    }
    fn current(&self, prior: &Absence) -> bool {
        snapshot(&self.scratch, Main, |tx| prior.current(tx, &self.key)).unwrap()
    }
    fn submit<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>, &Key) -> Result<T> + Send + 'static,
    ) -> Completion<T> {
        let key = self.key.clone();
        let job = Job::new(
            key.identity().worktree_id.clone(),
            Priority::Edit,
            move |tx| f(tx, &key),
        );
        let mut ticket = self.writers.writer(Main).submit(job).unwrap();
        let by = Instant::now() + Duration::from_secs(5);
        loop {
            if let Some(done) = ticket.poll() {
                return done;
            }
            assert!(Instant::now() < by);
            thread::sleep(Duration::from_millis(1));
        }
    }
    fn write<T: Send + 'static>(
        &self,
        f: impl Fn(&Transaction<'_>, &Key) -> Result<T> + Send + 'static,
    ) -> T {
        match self.submit(f) {
            Completion::Committed(value) => value,
            Completion::RolledBack { error, .. } | Completion::Ambiguous(error) => {
                panic!("{error}")
            }
        }
    }
}
