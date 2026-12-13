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
                .env("GIT_NO_REPLACE_OBJECTS", "1")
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

#[test]
fn gap_changes_are_taken_by_count_and_keying_cuts_off_old_failure_evidence() {
    let mut r = Rig::new();
    r.since.gaps.push((1., 2.));
    let l = StoreKind::Lint;
    assert_eq!(
        r.job(l, seed_lint(r.me.clone(), 50, "sq".into())),
        "Lint: linting has not started."
    );
    r.sql(l,r#"INSERT INTO checks VALUES(1,'x.js','eslint');
        INSERT INTO states VALUES ('wt',1,'fail','K','fail','F','blob',2,0,NULL,100);
        INSERT INTO transitions VALUES(NULL,'wt',1,'pass-to-fail','[{"rule":"a","message":"bad"}]','[]',2,100);"#);
    let first = prepare_lint(&r.scratch, r.read()).unwrap();
    assert!(first.lines.is_empty() && first.blocking.is_empty());
    assert!(r.ack(first.patch));
    r.sql(l,r#"UPDATE states SET judged_key='K2',judged_fingerprint='F2';
        INSERT INTO transitions VALUES(NULL,'wt',1,'fail-changed','[{"rule":"b","message":"\ud800"}]','[]',3,110);"#);
    let second = prepare_lint(&r.scratch, r.read()).unwrap();
    assert!(second.blocking.is_empty());
    assert_eq!(second.untold.len(), 1);
    assert_eq!(
        squeal_json::to_string(&squeal_json::Value::from(&second.lines[0])),
        r#""FAIL lint: x.js: findings not stored, +1 b (\ud800)""#
    );
    r.since.gaps.clear();
    assert_eq!(
        prepare_lint(&r.scratch, r.read()).unwrap().blocking[0].revision,
        2
    );
    r.sql(l,r#"INSERT INTO meta VALUES('lint-cursor:wt','{"revision":4,"environment":"new"}'),('lint-keying:wt','{"seq":1,"mode":"config","revision":4,"at":10,"transition":2}');"#);
    let third = prepare_lint(&r.scratch, r.read()).unwrap();
    assert!(third.blocking.is_empty() && third.untold.is_empty());
    assert_eq!(
        third.lines[0].as_str(),
        Some("Lint config changed: 1 file with findings now; my squeal lint lists them.")
    );
    assert!(r.ack(third.patch));
    assert!(!r.ack(second.patch));
}

#[test]
fn a_quiet_pending_file_delays_the_summary_even_while_held() {
    let r = Rig::new();
    let l = StoreKind::Lint;
    r.sql(l,r#"INSERT INTO checks VALUES(1,'x.js','eslint');
        INSERT INTO states VALUES ('wt',1,'pending',NULL,NULL,NULL,NULL,NULL,0,NULL,100);
        INSERT INTO meta VALUES('lint-cursor:wt','{"revision":1,"environment":"env"}'),
            ('lint-keying:wt','{"seq":1,"mode":"first","revision":1,"at":10,"transition":0}'),
            ('lint-quiet:wt','["x.js"]'),('lint-cpu-wait:wt','{"at":5,"since":1,"busy":21,"limit":18}');"#);
    assert_eq!(
        r.job(l, seed_lint(r.me.clone(), 50, "sq".into())),
        "Lint: linting, 0 of 1 file; waiting for CPU (21 busy, limit 18)."
    );
    r.sql(l, "INSERT INTO meta VALUES('lint-held:wt','group')");
    assert!(prepare_lint(&r.scratch, r.read()).unwrap().patch.is_none());
    r.sql(l,"UPDATE states SET outcome='fail',judged_key='K',judged_outcome='fail',judged_fingerprint='fp',judged_blob='b',judged_revision=1");
    let summary = prepare_lint(
        &r.scratch,
        Read {
            boundary: Boundary::Stop { ride: false },
            ..r.read()
        },
    )
    .unwrap();
    assert_eq!(
        summary.lines[0].as_str(),
        Some("Lint: 1 file with findings; my squeal lint lists them.")
    );
    assert!(summary.blocking.is_empty() && summary.untold.is_empty());
    assert!(r.ack(summary.patch));
    assert!(prepare_lint(&r.scratch, r.read()).unwrap().patch.is_none());
}
