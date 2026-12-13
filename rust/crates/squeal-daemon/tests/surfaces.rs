use rusqlite::Transaction;
use squeal_daemon::{
    scratch::Scratch,
    surfaces::*,
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::Generation;
use squeal_store::{
    StoreKind,
    repos::{Consumer, Registration},
};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    process::Command,
    time::{Duration, Instant},
};

#[path = "surfaces/lint.rs"]
mod lint;

struct Rig {
    writers: Writers,
    scratch: Scratch,
    me: Target,
    since: Registration,
    _dir: tempfile::TempDir,
}

impl Rig {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            Command::new("sh")
                .args(["-c", "umask 077; exec git init -q"])
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap())
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        let me = Target {
            consumer: Consumer {
                worktree_id: "wt".into(),
                session_id: "s".into(),
                agent_id: "main".into(),
            },
            generation: Generation(format!("g{}", "1".repeat(32))),
        };
        Self {
            writers,
            scratch,
            me,
            since: Registration {
                since: 1.,
                gaps: vec![],
                scanned: Some(1.),
                head: None,
            },
            _dir: dir,
        }
    }
    fn job<T: std::fmt::Debug + Send + 'static>(&self, kind: StoreKind, job: Job<T>) -> T {
        let mut ticket = self.writers.writer(kind).submit(job).unwrap();
        let start = Instant::now();
        loop {
            match ticket.poll() {
                Some(Completion::Committed(v)) => return v,
                Some(other) => panic!("{other:?}"),
                None => {
                    assert!(start.elapsed() < Duration::from_secs(5));
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
        }
    }
    fn sql(&self, kind: StoreKind, sql: impl Into<String>) {
        let sql = sql.into();
        self.job(
            kind,
            Job::new("wt", Priority::Edit, move |tx: &Transaction| {
                tx.execute_batch(&sql)
            }),
        )
    }
    fn mark(&self, kind: StoreKind, key: &str) -> Option<String> {
        use rusqlite::OptionalExtension;
        snapshot(&self.scratch, kind, |tx| {
            tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
                .optional()
        })
        .unwrap()
    }
    fn ack(&self, p: Option<Patch>) -> bool {
        let patch = p.unwrap();
        self.job(patch.side().store(), patch.acknowledge())
    }
    fn read(&self) -> Read<'_> {
        Read {
            target: &self.me,
            at: 5100,
            since: Some(&self.since),
            boundary: Boundary::Tool,
            command: "my squeal",
            blocking: true,
        }
    }
}
#[path = "surfaces/code.rs"]
mod code;
