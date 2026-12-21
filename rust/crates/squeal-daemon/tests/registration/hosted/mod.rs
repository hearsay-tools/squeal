//! Fixtures: one clone, its execution host over a private runtime directory,
//! a private user config directory, and a resolver each test can hold,
//! fail or count per root.
#[path = "first_turn.rs"]
mod first_turn;
#[path = "startup.rs"]
mod startup;

use crate::daemon::host_pool::runtime::{CpuSource, Options, Platform, Runtime};
use crate::daemon::host_pool::settings::{self as host_settings, Inputs};
use crate::daemon::host_pool::thread::Health;
use crate::daemon::registration::hosted::{Resolve, Root};
use crate::daemon::registration::{Exit, Handle, Owners};
use crate::daemon::scratch::Scratch;
use crate::daemon::socket::Settings;
use crate::daemon::writer::{self, Writer, Writers};
use crate::engine::{self, Repo, end};
use crate::hp;
use rusqlite::OptionalExtension;
use squeal_store::StoreKind;
use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use std::{fs, io};

/// What the resolver does for one root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Pass,
    /// Waits until `Gate::release`.
    Hold,
    Fail,
    /// Returns a `Config` naming another worktree id.
    Rename,
}

#[derive(Default)]
struct State {
    steps: HashMap<PathBuf, Step>,
    calls: HashMap<PathBuf, usize>,
    /// Wall ms each root's resolver returned.
    returned: HashMap<PathBuf, i64>,
    holding: HashMap<PathBuf, bool>,
}

/// Shared with the resolver: per-root steps, call counts and return times.
#[derive(Clone, Default)]
pub struct Gate(Arc<(Mutex<State>, Condvar)>);

impl Gate {
    pub fn set(&self, root: &Path, step: Step) {
        let (state, changed) = &*self.0;
        state.lock().unwrap().steps.insert(root.into(), step);
        changed.notify_all();
    }
    pub fn release(&self, root: &Path) {
        self.set(root, Step::Pass);
    }
    pub fn calls(&self, root: &Path) -> usize {
        let state = self.0.0.lock().unwrap();
        state.calls.get(root).copied().unwrap_or(0)
    }
    pub fn returned(&self, root: &Path) -> Option<i64> {
        self.0.0.lock().unwrap().returned.get(root).copied()
    }
    /// Waits until `root`'s resolver is inside a `Hold`.
    pub fn holding(&self, root: &Path) {
        let (state, changed) = &*self.0;
        let by = Instant::now() + Duration::from_secs(15);
        let mut s = state.lock().unwrap();
        while !s.holding.get(root).copied().unwrap_or(false) {
            let left = by
                .checked_duration_since(Instant::now())
                .expect("never held");
            s = changed.wait_timeout(s, left).unwrap().0;
        }
    }
    /// Whether the `Config` should name another id.
    fn enter(&self, root: &Path) -> io::Result<bool> {
        let (state, changed) = &*self.0;
        let mut s = state.lock().unwrap();
        *s.calls.entry(root.into()).or_default() += 1;
        loop {
            match s.steps.get(root).copied().unwrap_or(Step::Pass) {
                Step::Pass => break,
                Step::Rename => {
                    s.returned.insert(root.into(), hp::wall_ms());
                    return Ok(true);
                }
                Step::Fail => return Err(io::Error::other("resolution refused")),
                Step::Hold => {
                    s.holding.insert(root.into(), true);
                    changed.notify_all();
                    s = changed.wait(s).unwrap();
                }
            }
        }
        s.holding.insert(root.into(), false);
        s.returned.insert(root.into(), hp::wall_ms());
        Ok(false)
    }
}

/// A test wrapper over 372's `settings::resolve`, which cannot fail yet:
/// the gate stands for 403's refusals. Not a production resolver.
pub fn resolver(gate: Gate, cpus: usize) -> Resolve {
    Box::new(move |r: &Root<'_>| {
        let rename = gate.enter(r.root)?;
        let inputs = Inputs {
            worktree_id: r.worktree_id,
            root: r.root,
            common_dir: r.common_dir,
            env: r.env,
            cpus,
        };
        // 403 joins here: `host_settings::resolve(&inputs)?.config`.
        let mut config = host_settings::resolve(&inputs).config;
        if rename {
            config.id = "another-worktree".into();
        }
        Ok(config)
    })
}

/// One clone's scratch, Main writer and main root.
pub struct Store {
    pub scratch: Scratch,
    pub writer: Writer,
    pub root: PathBuf,
    _keep: Box<dyn Any>,
}

impl Store {
    /// The development scratch of `Repo` (`is_live` false).
    pub fn dev(repo: Repo) -> Self {
        Self {
            scratch: repo.scratch.clone(),
            writer: repo.writer.clone(),
            root: repo.root.clone(),
            _keep: Box::new(repo),
        }
    }

    /// A live scratch (`is_live` true), where retirement clears running
    /// claims (`claims::clear`). `XDG_RUNTIME_DIR` is the test's own.
    pub fn live() -> Self {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().canonicalize().unwrap().join("repo");
        fs::create_dir(&root).unwrap();
        crate::common::git(&root, &["init", "-q"]);
        fs::write(root.join("tracked"), "hello").unwrap();
        crate::common::git(&root, &["add", "."]);
        crate::common::git(&root, &["commit", "-qm", "init"]);
        let scratch = Scratch::ensure_live(&root).unwrap();
        assert!(scratch.is_live());
        let writers = Writers::open(&scratch).unwrap();
        Self {
            writer: writers.writer(StoreKind::Main),
            scratch,
            root,
            _keep: Box::new((writers, tmp)),
        }
    }

    pub fn read<T>(&self, f: impl FnOnce(&rusqlite::Transaction) -> rusqlite::Result<T>) -> T {
        let by = Instant::now() + Duration::from_secs(5);
        writer::snapshot_until(&self.scratch, StoreKind::Main, by, f).unwrap()
    }

    /// Fault injection only, as `Repo::fault_db`.
    pub fn fault_db(&self) -> rusqlite::Connection {
        use rusqlite::OpenFlags as Flags;
        rusqlite::Connection::open_with_flags(
            self.scratch.database(StoreKind::Main).unwrap(),
            Flags::SQLITE_OPEN_READ_WRITE | Flags::SQLITE_OPEN_NOFOLLOW,
        )
        .unwrap()
    }

    fn temp(&self) -> PathBuf {
        use std::os::unix::fs::DirBuilderExt;
        let tmp = self.root.parent().unwrap().join("owners");
        fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
        tmp
    }
}

/// A clone, its execution host and its hosted owners.
pub struct Hosted {
    pub repo: Store,
    pub dir: hp::Runtime,
    pub config: PathBuf,
    pub gate: Gate,
    pub runtime: Arc<Runtime>,
    pub owners: Owners,
}

impl Hosted {
    pub fn new(repo: Store, label: &str, limit: usize) -> Self {
        let dir = hp::Runtime::new(label);
        let config = dir.0.join("config");
        fs::create_dir(&config).unwrap();
        let gate = Gate::default();
        let runtime = Arc::new(
            Runtime::start(Options {
                limit: limit.try_into().unwrap(),
                registrations: 4.try_into().unwrap(),
                origin: Instant::now(),
                platform: Platform {
                    cpu: CpuSource::Absent,
                    ..Platform::current()
                },
            })
            .unwrap(),
        );
        let owners = Owners::hosted(
            repo.scratch.clone(),
            repo.writer.clone(),
            runtime.clone(),
            repo.temp(),
            Duration::from_secs(30),
            resolver(gate.clone(), 8),
        )
        .unwrap();
        Self {
            repo,
            dir,
            config,
            gate,
            runtime,
            owners,
        }
    }

    /// The user config every registration here reads (`capacity`).
    pub fn user_config(&self, json: &str) {
        let dir = self.config.join("squeal");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("config.json"), json).unwrap();
    }

    /// `root`'s registration, naming this runtime and config directory.
    pub fn settings(&self, root: &Path) -> Settings {
        let mut s = engine::settings(root);
        s.env
            .insert("XDG_RUNTIME_DIR".into(), self.dir.0.clone().into());
        s.env
            .insert("XDG_CONFIG_HOME".into(), self.config.clone().into());
        s
    }

    pub fn start(&self, root: &Path) -> io::Result<Handle> {
        self.owners.start(self.settings(root))
    }

    /// Teardown in the documented order: no quarantine, every `Owners`
    /// dropped, then the only `Arc` back and a bounded finish.
    pub fn finish(self) -> Health {
        let Self {
            repo,
            dir,
            runtime,
            owners,
            ..
        } = self;
        assert_eq!(owners.quarantined(), 0, "a quarantined root holds the pool");
        drop(owners);
        let runtime = Arc::try_unwrap(runtime)
            .ok()
            .expect("an owner thread still holds the runtime");
        let health = runtime
            .finish(Duration::from_secs(5))
            .ok()
            .expect("still draining");
        let all: Vec<usize> = (0..8).collect();
        assert!(hp::busy_elsewhere(&dir, &all).is_empty(), "no permit leaks");
        drop(repo);
        health
    }
}

pub fn id(root: &Path) -> String {
    squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap())
}

/// The 393 serving witness for `root`, as stored.
pub fn serving(repo: &Store, root: &Path) -> Option<String> {
    let key = format!("dev.ledger.{}.serving", id(root));
    repo.read(|tx| {
        tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
            .optional()
    })
}

/// Every ledger row of `root` (the journal's registration writes them).
pub fn ledger_rows(repo: &Store, root: &Path) -> i64 {
    let like = format!("dev.ledger.{}.%", id(root));
    repo.read(|tx| {
        tx.query_row("SELECT count(*) FROM meta WHERE key LIKE ?", [like], |r| {
            r.get(0)
        })
    })
}

/// A running claim on `root`'s id left by an earlier or foreign owner.
pub fn claim_running(repo: &Store, root: &Path) {
    repo.fault_db()
        .execute(
            "INSERT INTO test_file_keys VALUES(?,'app','x.test.mjs','K',1,'running')",
            [id(root)],
        )
        .unwrap();
}

pub fn claim(repo: &Store, root: &Path) -> Option<String> {
    repo.read(|tx| {
        tx.query_row(
            "SELECT pending FROM test_file_keys WHERE worktree_id=? AND path='x.test.mjs'",
            [id(root)],
            |r| r.get(0),
        )
        .optional()
        .map(Option::flatten)
    })
}

pub fn retire(h: &Handle) -> Exit {
    h.retire(end()).unwrap()
}
