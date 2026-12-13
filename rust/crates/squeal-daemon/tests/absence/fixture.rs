use rusqlite::{Result, Transaction};
use squeal_daemon::{
    consumers::{Absence, Facts, Key},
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

pub(super) fn facts() -> Facts {
    Facts::new(1, Harness::Codex)
}

pub(super) fn git(root: &Path, args: &[&str]) {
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

pub(super) fn fixture() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    git(&root, &["init", "-q"]);
    Scratch::initialize(&root).unwrap();
    dir
}

pub(super) struct Owner {
    writers: Writers,
    pub(super) scratch: Scratch,
    pub(super) key: Key,
    _guard: ServerGuard,
}
impl Owner {
    pub(super) fn open(path: &Path) -> Self {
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
    pub(super) fn absence(&self) -> Absence {
        snapshot(&self.scratch, Main, |tx| self.key.absence(tx))
            .unwrap()
            .unwrap()
    }
    pub(super) fn current(&self, prior: &Absence) -> bool {
        snapshot(&self.scratch, Main, |tx| prior.current(tx, &self.key)).unwrap()
    }
    pub(super) fn submit<T: Send + 'static>(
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
    pub(super) fn write<T: Send + 'static>(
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
