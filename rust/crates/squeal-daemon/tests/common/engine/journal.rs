use super::super::daemon as squeal_daemon;
use squeal_daemon::{
    journal::{Journal, Progress},
    results::Notification,
    scratch::Scratch,
    writer::{self, Writer, Writers},
};
use squeal_engine::assembly::{Registration, Write};
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{
    collections::BTreeMap,
    ffi::OsString,
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::{Duration, Instant},
};

use crate::common::git;
pub struct Repo {
    pub writers: Writers,
    pub writer: Writer,
    pub scratch: Scratch,
    pub root: PathBuf,
    _tmp: tempfile::TempDir,
}
impl Repo {
    pub fn new() -> Self {
        Self::init(|_| {})
    }
    pub fn live(test: &str, baseline: bool) -> Self {
        Self::init(|root| {
            let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
            let baseline = if baseline {
                r#""baseline":{"onStart":"lookup-then-run-missing"},"#
            } else {
                ""
            };
            let policy = format!(
                r#"{{{baseline}
              "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
              "coverage":{{"enabled":false}}
            }}"#
            );
            fs::write(root.join("squeal.config.json"), policy).unwrap();
            fs::create_dir(root.join("node_modules")).unwrap();
            fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
            fs::write(root.join("x.test.mjs"), test).unwrap();
            for name in ["repo.mjs", "peer.mjs"] {
                fs::write(root.join(name), "export default 1;").unwrap();
            }
        })
    }
    pub fn init(setup: impl FnOnce(&Path)) -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        fs::DirBuilder::new().mode(0o700).create(&root).unwrap();
        git(&root, &["init", "-q"]);
        fs::write(root.join("tracked"), "hello").unwrap();
        setup(&root);
        git(&root, &["add", "."]);
        git(
            &root,
            &[
                "-c",
                "user.name=T",
                "-c",
                "user.email=t@example.org",
                "commit",
                "-qm",
                "init",
            ],
        );
        let scratch = Scratch::initialize(&root).unwrap();
        let writers = Writers::open(&scratch).unwrap();
        Self {
            writer: writers.writer(StoreKind::Main),
            scratch,
            root,
            writers,
            _tmp: tmp,
        }
    }
    pub fn close(self) -> std::io::Result<()> {
        self.writers.close()?;
        self._tmp.close()
    }
    pub fn linked(&self) -> PathBuf {
        git(
            &self.root,
            &["worktree", "add", "-q", "--detach", "../peer"],
        );
        let peer = self.root.parent().unwrap().join("peer");
        fs::create_dir(peer.join("node_modules")).unwrap();
        peer
    }
    pub fn start(&self, incarnation: &str) -> Journal {
        self.at(&self.root, incarnation)
    }
    pub fn at(&self, root: &Path, incarnation: &str) -> Journal {
        Journal::start(
            &self.scratch,
            &self.writer,
            self.registration(root, incarnation),
            0,
            100,
        )
        .unwrap()
    }
    pub fn registration(&self, root: &Path, incarnation: &str) -> Registration {
        self.registration_with(root, incarnation, |_| {})
    }
    pub fn registration_with(
        &self,
        root: &Path,
        incarnation: &str,
        configure: impl FnOnce(&mut BTreeMap<OsString, OsString>),
    ) -> Registration {
        let tmp = self.root.parent().unwrap().join(incarnation);
        fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
        // Non-live cases stop before a host is launched.
        let node = PathBuf::from(
            std::env::var_os("SQUEAL_NODE").unwrap_or_else(|| "/usr/bin/true".into()),
        );
        let mut vars = [
            (
                "PATH".into(),
                squeal_worktree::path_first(&node, None).unwrap(),
            ),
            ("GIT_NO_REPLACE_OBJECTS".into(), "1".into()),
        ]
        .into();
        configure(&mut vars);
        let env = WorktreeEnv::new(
            root.into(),
            tmp,
            self.root.parent().unwrap().into(),
            "/usr/bin/git".into(),
            Some(node),
            vars,
        )
        .unwrap();
        let mut reg = Registration::new(
            env,
            concat!(
                env!("CARGO_MANIFEST_DIR"),
                "/../../../plugins/claude-code/dist/cli/squeal.mjs"
            )
            .into(),
            incarnation.into(),
        );
        // A Mac of the CI can keep every new process waiting for 5 s.
        reg.git_timeout = Duration::from_secs(20);
        reg
    }
    pub fn read<T>(&self, f: impl FnOnce(&rusqlite::Transaction) -> rusqlite::Result<T>) -> T {
        let deadline = Instant::now() + Duration::from_secs(5);
        writer::snapshot_until(&self.scratch, StoreKind::Main, deadline, f).unwrap()
    }
}
pub fn commit(j: &mut Journal) -> Vec<Notification> {
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < Duration::from_secs(5));
        match j.poll(9999).unwrap() {
            Progress::Idle => panic!("missing write"),
            Progress::Committed(v) => return v,
            Progress::Pending => thread::sleep(Duration::from_millis(1)),
        }
    }
}

pub const PASS: &str = "import test from 'node:test'; test('works',()=>{});";

// A frozen epoch puts the peer and this owner at the same recorded time.
pub fn drive(j: &mut Journal, stop: impl Fn(&Journal) -> bool) -> Vec<Notification> {
    drive_at(j, 1, stop)
}
/// `now`: in ms, for what waits a time, such as a file that rests.
pub fn drive_at(j: &mut Journal, now: u64, stop: impl Fn(&Journal) -> bool) -> Vec<Notification> {
    let mut news = vec![];
    let start = Instant::now();
    loop {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "{:?}",
            j.engine().status()
        );
        if j.engine().pending().is_none() {
            j.sync_shared().unwrap();
        }
        j.engine_mut().step(now, 1000).unwrap();
        assert!(
            j.engine().control().problem.is_none(),
            "{:?}",
            j.engine().status()
        );
        if stop(j) {
            return news;
        }
        if let Progress::Committed(v) = j.poll(1000).unwrap() {
            news.extend(v);
        }
        if stop(j) {
            return news;
        }
        thread::sleep(Duration::from_millis(2));
    }
}

pub fn settle(j: &mut Journal) -> Vec<Notification> {
    drive(j, |j| {
        j.engine().control().ready && j.engine().status().files[0].current
    })
}
pub fn ready(j: &mut Journal) {
    j.engine_mut().hold_until(Some(u64::MAX));
    assert!(drive(j, |j| j.engine().control().ready).is_empty());
    assert!(!j.engine().control().running);
}
pub fn result(j: &mut Journal) {
    assert!(
        drive(j, |j| matches!(
            j.engine().pending(),
            Some((_, Write::Results(_)))
        ))
        .is_empty()
    );
}

#[track_caller]
pub fn until(done: impl FnMut() -> bool) {
    crate::poll::until(Instant::now() + Duration::from_secs(5), 1, done);
}

impl Repo {
    /// Stable's rules on the rows as a stop leaves them: it writes out what a new
    /// file made unproven, which stable cannot see otherwise (032-1256).
    pub fn reader(&self, script: &str, args: &[&str]) {
        let mut store = self.scratch.database(StoreKind::Main).unwrap();
        let tmp = tempfile::tempdir().unwrap();
        let marks = "SELECT substr(key,15) FROM meta WHERE key GLOB 'dev.withdrawn.*'";
        let db = self.fault_db();
        let marks: Vec<String> = (db.prepare(marks).unwrap())
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        if !marks.is_empty() && !script.ends_with("prune.mjs") {
            // On a Mac the folder is behind a link, and this store follows none.
            store = tmp.path().canonicalize().unwrap().join("copy.sqlite");
            db.execute("VACUUM INTO ?", [store.to_str().unwrap()])
                .unwrap();
            let mut copy = rusqlite::Connection::open(&store).unwrap();
            squeal_store::withdrawn::hide(&copy, false).unwrap();
            let tx = copy.transaction().unwrap();
            for worktree in marks {
                squeal_daemon::results::settle(&tx, &worktree).unwrap();
            }
            tx.commit().unwrap();
        }
        drop(db);
        let mut child = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
            .env_clear()
            .arg(
                Path::new(env!("CARGO_MANIFEST_DIR"))
                    .join("tests")
                    .join(script),
            )
            .arg(store)
            .args(args)
            .spawn()
            .unwrap();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(8) {
            if let Some(status) = child.try_wait().unwrap() {
                assert!(status.success());
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        child.kill().unwrap();
        child.wait().unwrap();
        panic!("TS reader timed out");
    }

    // Fault injector only. No schema changes and no other database opens.
    pub fn fault_db(&self) -> rusqlite::Connection {
        use rusqlite::OpenFlags as Flags;
        rusqlite::Connection::open_with_flags(
            self.scratch.database(StoreKind::Main).unwrap(),
            Flags::SQLITE_OPEN_READ_WRITE | Flags::SQLITE_OPEN_NOFOLLOW,
        )
        .unwrap()
    }

    // Hold the real BEGIN IMMEDIATE past the writer's seven attempts. Leave
    // the same owned capture paused before resubmission.
    pub fn rollback(&self, j: &mut Journal) {
        let stats = self.writer.stats();
        let db = self.fault_db();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let token = j.engine().pending().unwrap().0;
        assert!(matches!(j.poll(1000).unwrap(), Progress::Pending));
        until(|| self.writer.stats().failures > stats.failures);
        assert_eq!(self.writer.stats().busy_attempts, stats.busy_attempts + 7);
        db.execute_batch("ROLLBACK").unwrap();
        // A fence proves even reply delivery happened before consuming rollback.
        squeal_daemon::journal::fence(&self.writer, j.engine().worktree()).unwrap();
        assert!(matches!(j.poll(1000).unwrap(), Progress::Pending));
        assert_eq!(j.engine().pending().unwrap().0, token);
    }
}
