//! 032-436: a live native root holds its 001 D10 singleton
//! (`squeal/locks/<id>.sqlite`) from before its journal and remote leases
//! until its teardown ends, so stable probes in other clones read it as
//! `unknown`. Probes here are the stable `lockFree` shape: a fresh
//! connection, no busy timeout, exclusive mode, `BEGIN EXCLUSIVE`.
#![cfg(unix)]
use rusqlite::{Connection, ErrorCode, OpenFlags, OptionalExtension};
use squeal_daemon as daemon;
#[allow(dead_code)]
mod common;
#[path = "common/engine/mod.rs"]
#[allow(dead_code)]
mod engine;
#[path = "common/poll.rs"]
#[allow(dead_code)]
mod poll;

use daemon::registration::{Handle, Owners};
use daemon::scratch::Scratch;
use daemon::writer::{self, Writer, Writers};
use engine::{end, settings, wait};
use squeal_scheduler::capacity::Capacity;
use squeal_store::StoreKind;
use std::{
    fs,
    os::unix::fs::{DirBuilderExt, symlink},
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

struct Live {
    scratch: Scratch,
    writer: Writer,
    root: PathBuf,
    _keep: (Writers, tempfile::TempDir),
}

impl Live {
    fn new() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        common::git(&root, &["init", "-q"]);
        fs::write(root.join("tracked"), "hello").unwrap();
        common::git(&root, &["add", "."]);
        common::git(&root, &["commit", "-qm", "init"]);
        let scratch = Scratch::ensure_live(&root).unwrap();
        assert!(scratch.is_live());
        let writers = Writers::open(&scratch).unwrap();
        Self {
            writer: writers.writer(StoreKind::Main),
            scratch,
            root,
            _keep: (writers, tmp),
        }
    }
    fn linked(&self) -> PathBuf {
        common::git(
            &self.root,
            &["worktree", "add", "-q", "--detach", "../peer"],
        );
        self.root.parent().unwrap().join("peer")
    }
    fn owners(&self) -> Owners {
        let tmp = self.root.parent().unwrap().join("owners");
        let _ = fs::DirBuilder::new().mode(0o700).create(&tmp);
        Owners::new(
            self.scratch.clone(),
            self.writer.clone(),
            Capacity::new(2.try_into().unwrap(), 4.try_into().unwrap()),
            tmp,
            Duration::from_secs(30),
        )
        .unwrap()
    }
    fn locks(&self) -> PathBuf {
        self.scratch.common_dir().join("squeal/locks")
    }
    fn lock(&self, root: &Path) -> PathBuf {
        self.locks().join(format!("{}.sqlite", id(root)))
    }
    fn claim_running(&self, root: &Path) {
        let db = Connection::open_with_flags(
            self.scratch.database(StoreKind::Main).unwrap(),
            OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
        )
        .unwrap();
        db.execute(
            "INSERT INTO test_file_keys VALUES(?,'app','x.test.mjs','K',1,'running')",
            [id(root)],
        )
        .unwrap();
    }
    fn claim(&self, root: &Path) -> Option<String> {
        let by = Instant::now() + Duration::from_secs(5);
        writer::snapshot_until(&self.scratch, StoreKind::Main, by, |tx| {
            tx.query_row(
                "SELECT pending FROM test_file_keys WHERE worktree_id=? AND path='x.test.mjs'",
                [id(root)],
                |r| r.get(0),
            )
            .optional()
            .map(Option::flatten)
        })
        .unwrap()
    }
}

fn id(root: &Path) -> String {
    squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap())
}

/// Stable `lockFree` (`absent` when missing or free): a fresh connection.
fn held(path: &Path) -> bool {
    if fs::symlink_metadata(path).is_err() {
        return false;
    }
    hold(path).is_none()
}

/// A contender: the lock as a stable daemon takes it, or `None` when held.
fn hold(path: &Path) -> Option<Connection> {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    let db = Connection::open(path).unwrap();
    db.busy_timeout(Duration::ZERO).unwrap();
    match db.execute_batch("PRAGMA locking_mode=EXCLUSIVE; BEGIN EXCLUSIVE") {
        Ok(()) => Some(db),
        Err(e) if e.sqlite_error_code() == Some(ErrorCode::DatabaseBusy) => None,
        Err(e) => panic!("{e}"),
    }
}

/// Started and published (no Node here, so never `ready`).
fn ready(h: &Handle) {
    wait(|| h.last().is_ok());
}

#[test]
fn a_live_root_holds_its_lock_until_retirement_returns() {
    let live = Live::new();
    let owners = live.owners();
    let lock = live.lock(&live.root);
    assert!(!lock.exists());
    let h = owners.start(settings(&live.root)).unwrap();
    ready(&h);
    assert!(held(&lock));
    // Repeated probes from this process never release it (SQLite defers the
    // close of a probe's descriptor while another connection holds locks).
    for _ in 0..20 {
        assert!(held(&lock));
    }
    assert!(h.status(false, end()).is_ok());
    let exit = h.retire(end()).unwrap();
    assert!(!exit.failed, "{exit:?}");
    assert!(!held(&lock), "released before retirement returned");
    // Nothing but the lock file: no journal, sidecar or other marker.
    let names: Vec<String> = fs::read_dir(live.locks())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, [format!("{}.sqlite", id(&live.root))]);
}

#[test]
fn siblings_hold_and_release_their_own_locks() {
    let live = Live::new();
    let peer = live.linked();
    let owners = live.owners();
    let a = owners.start(settings(&live.root)).unwrap();
    let b = owners.start(settings(&peer)).unwrap();
    ready(&a);
    ready(&b);
    assert!(held(&live.lock(&live.root)) && held(&live.lock(&peer)));
    assert!(!a.retire(end()).unwrap().failed);
    assert!(!held(&live.lock(&live.root)));
    assert!(held(&live.lock(&peer)), "the sibling keeps its own");
    assert!(b.status(false, end()).is_ok());
    // The same root registers again and takes its lock back.
    let again = owners.start(settings(&live.root)).unwrap();
    ready(&again);
    assert!(held(&live.lock(&live.root)));
    assert!(!again.retire(end()).unwrap().failed);
    assert!(!b.retire(end()).unwrap().failed);
    assert!(!held(&live.lock(&peer)));
}

#[test]
fn a_held_legacy_lock_refuses_without_clearing_its_claims() {
    let live = Live::new();
    let lock = live.lock(&live.root);
    live.claim_running(&live.root);
    let contender = hold(&lock).unwrap();
    let owners = live.owners();
    let began = Instant::now();
    let h = owners.start(settings(&live.root)).unwrap();
    wait(|| h.finished());
    assert!(
        began.elapsed() >= Duration::from_millis(1500),
        "a window, not one try"
    );
    assert!(h.last().is_err(), "never served");
    assert!(h.retire(end()).unwrap().failed);
    assert_eq!(live.claim(&live.root).as_deref(), Some("running"));
    assert!(hold(&lock).is_none(), "the contender still holds it");
    drop(contender);
    let next = owners.start(settings(&live.root)).unwrap();
    ready(&next);
    assert!(held(&lock));
    assert!(!next.retire(end()).unwrap().failed);
    assert_ne!(live.claim(&live.root).as_deref(), Some("running"));
}

#[test]
fn a_momentary_probe_does_not_refuse() {
    let live = Live::new();
    let lock = live.lock(&live.root);
    let probe = hold(&lock).unwrap();
    let owners = live.owners();
    let h = owners.start(settings(&live.root)).unwrap();
    std::thread::sleep(Duration::from_millis(200));
    drop(probe);
    ready(&h);
    assert!(held(&lock));
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
fn a_stop_while_waiting_ends_the_wait_without_serving() {
    let live = Live::new();
    let lock = live.lock(&live.root);
    let contender = hold(&lock).unwrap();
    let owners = live.owners();
    let h = owners.start(settings(&live.root)).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    let began = Instant::now();
    h.stop();
    wait(|| h.finished());
    assert!(began.elapsed() < Duration::from_millis(1000));
    assert!(h.last().is_err());
    h.retire(end()).unwrap();
    assert!(hold(&lock).is_none());
    drop(contender);
}

#[test]
fn unsafe_lock_paths_fail_closed() {
    for case in ["dir-link", "file-link", "hard-link", "world-writable"] {
        let live = Live::new();
        let locks = live.locks();
        let lock = live.lock(&live.root);
        let elsewhere = live.root.parent().unwrap().join("elsewhere");
        fs::create_dir(&elsewhere).unwrap();
        match case {
            "dir-link" => symlink(&elsewhere, &locks).unwrap(),
            "file-link" => {
                fs::create_dir(&locks).unwrap();
                fs::write(elsewhere.join("x.sqlite"), "").unwrap();
                symlink(elsewhere.join("x.sqlite"), &lock).unwrap();
            }
            "hard-link" => {
                fs::create_dir(&locks).unwrap();
                fs::write(elsewhere.join("x.sqlite"), "").unwrap();
                fs::hard_link(elsewhere.join("x.sqlite"), &lock).unwrap();
            }
            _ => {
                use std::os::unix::fs::PermissionsExt;
                fs::create_dir(&locks).unwrap();
                fs::set_permissions(&locks, fs::Permissions::from_mode(0o777)).unwrap();
            }
        }
        let owners = live.owners();
        let h = owners.start(settings(&live.root)).unwrap();
        wait(|| h.finished());
        assert!(h.last().is_err(), "{case}");
        assert!(h.retire(end()).unwrap().failed, "{case}");
        assert!(fs::read_dir(&elsewhere).unwrap().count() <= 1, "{case}");
    }
}

#[test]
fn a_development_root_takes_no_lock() {
    let repo = engine::Repo::new();
    let owners = engine::owners(&repo);
    let h = owners.start(settings(&repo.root)).unwrap();
    ready(&h);
    assert!(!repo.scratch.common_dir().join("squeal/locks").exists());
    assert!(!h.retire(end()).unwrap().failed);
}

/// 032-573: the reason was only in the daemon's memory.
#[test]
fn a_dropped_run_or_runner_is_logged_once_with_its_reason() {
    let live = Live::new();
    let owners = live.owners();
    let h = owners.start(settings(&live.root)).unwrap();
    wait(|| h.last().is_ok_and(|o| o.last_loss));
    std::thread::sleep(Duration::from_millis(1200)); // Its retry has the same reason.
    h.retire(end()).unwrap();
    let log = format!("squeal/logs/daemon-{}.log", id(&live.root));
    let log = fs::read_to_string(live.scratch.common_dir().join(log)).unwrap();
    let lines: Vec<_> = log.lines().collect();
    assert_eq!(lines.len(), 1, "{log}");
    assert!(
        lines[0].contains("a run or a runner was dropped: "),
        "{log}"
    );
}

/// They went to stderr, which a detached daemon does not have. So nobody could
/// tell how long a new machine took.
#[test]
fn a_remote_lane_writes_its_lines_to_the_daemon_log() {
    let live = Live::new();
    let mut s = settings(&live.root);
    let home = s.home.clone();
    fs::create_dir_all(home.join(".config/squeal")).unwrap();
    let pools = r#"{"repositories":{"ROOT":{"provider":"command","providerConfig":{
        "acquire":["/bin/echo","{\"v\":1,\"id\":\"one\",\"destination\":\"box\"}"],
        "release":["/bin/true"]},"start":"eager","runners":"all","lanes":"all",
        "whenLost":"not-run","diskCheck":{"enabled":false}}}}"#;
    fs::write(
        home.join(".config/squeal/pools.json"),
        pools.replace("ROOT", live.root.to_str().unwrap()),
    )
    .unwrap();
    // No machine is there, and no test may look for one.
    symlink("/bin/false", home.join("ssh")).unwrap();
    let path = s.env.remove(std::ffi::OsStr::new("PATH")).unwrap();
    let path = squeal_worktree::path_first(&home.join("ssh"), Some(&path)).unwrap();
    s.env.insert("PATH".into(), path);
    let owners = live.owners();
    let h = owners.start(s).unwrap();
    let log = format!("squeal/logs/daemon-{}.log", id(&live.root));
    let log = live.scratch.common_dir().join(log);
    let at = |text: &str| {
        let log = fs::read_to_string(&log).unwrap_or_default();
        log.lines()
            .position(|l| l.ends_with(&format!("squeal daemon: {text}")))
    };
    wait(|| at("remote machine cmd:one acquired at box").is_some());
    let asked = at("remote machine asked for (command)");
    assert!(asked.is_some() && asked < at("remote machine cmd:one acquired at box"));
    h.retire(end()).unwrap();
}

/// 032-665: a session without its registration hears nothing. Its hook had
/// ended with no output, and the daemon's log did not say why.
#[test]
fn a_refused_start_is_in_the_log_with_its_reason() {
    use daemon::{
        consumers::{Facts, Key, Opened},
        lifecycle::{Offline, Open, Owner, Seed, Sides},
    };
    use squeal_hooks::{Harness, Hook, Lifecycle, Origin};
    struct Refused;
    impl Seed for Refused {
        type Data = ();
        fn read(&self, _: &rusqlite::Transaction<'_>, _: &Key) -> rusqlite::Result<(Facts, ())> {
            Ok((Facts::new(1, Harness::ClaudeCode), ()))
        }
        fn save(&self, _: &rusqlite::Transaction<'_>, _: &Opened, _: &()) -> rusqlite::Result<()> {
            let why = "the record of a start has 1048577 bytes, over 1048576";
            Err(rusqlite::Error::ToSqlConversionFailure(why.into()))
        }
    }
    let live = Live::new();
    let owner = Owner::new(&live.scratch, &live._keep.0, |_, _| Ok(()));
    let hook = Hook {
        harness: Harness::ClaudeCode,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("startup".into()),
            },
        },
    };
    let sides = Sides {
        code: None,
        not_measured: vec![],
        lint: false,
    };
    let op = Open::Request(&hook);
    let refused = owner.open(&live.root, op, Refused, sides, &mut Offline, end());
    assert!(refused.is_err());
    let log = format!("squeal/logs/daemon-{}.log", id(&live.root));
    let log = live.scratch.common_dir().join(log);
    wait(|| fs::read_to_string(&log).is_ok_and(|t| t.contains("has 1048577 bytes, over 1048576")));
}
