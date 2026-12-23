//! A monotonic clock the test moves, a fake clone source over it, and a
//! private runtime directory for the driver.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::atomic::{AtomicI64, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use squeal_daemon::host_pool::cpu::{Clock, CloneSource, CloneSplit, Sample};
use squeal_daemon::host_pool::{Acquired, HostPools};
use squeal_presence::host::HostEnv;
use squeal_scheduler::capacity::host::{Ask, Config, Kind, Lane};

/// The agent's monotonic clock in ms, moved by the test.
#[derive(Clone, Default)]
pub struct Mono(Arc<AtomicU64>);

impl Mono {
    pub fn now(&self) -> f64 {
        f64::from_bits(self.0.load(Ordering::SeqCst))
    }
    pub fn advance(&self, ms: f64) {
        self.0.store((self.now() + ms).to_bits(), Ordering::SeqCst);
    }
    pub fn clock(&self) -> Clock {
        let me = self.clone();
        Box::new(move || me.now())
    }
}

/// What the fake tree and host use now; `None` cannot be read now.
#[derive(Clone, Copy)]
pub struct Rates {
    pub tree: Option<f64>,
    pub host: Option<f64>,
}

/// A clone source like `CloneCpu`: each value is the rate over the window
/// since the previous sample, `None` at the first and until two good reads.
pub struct Fake {
    mono: Mono,
    rates: Arc<Mutex<Rates>>,
    has_host: bool,
    last: (bool, bool),
}

impl CloneSource for Fake {
    fn sample(&mut self) -> Sample {
        let r = *self.rates.lock().unwrap();
        let at = self.mono.now();
        let tree = r.tree.filter(|_| self.last.0);
        let host = r.host.filter(|_| self.last.1);
        self.last = (r.tree.is_some(), r.host.is_some() && self.has_host);
        Sample {
            tree,
            tree_at: at,
            host: host.filter(|_| self.has_host),
            host_at: at,
        }
    }
    fn has_host(&self) -> bool {
        self.has_host
    }
}

/// A split over a fake source, and the handle that sets its rates.
pub struct Rig {
    pub mono: Mono,
    pub rates: Arc<Mutex<Rates>>,
}

impl Rig {
    pub fn new(tree: f64, host: Option<f64>) -> (Self, CloneSplit) {
        let mono = Mono::default();
        mono.advance(1_000.0);
        let rates = Arc::new(Mutex::new(Rates {
            tree: Some(tree),
            host,
        }));
        let fake = Fake {
            mono: mono.clone(),
            rates: rates.clone(),
            has_host: host.is_some(),
            last: (false, false),
        };
        let split = CloneSplit::new(Some(Box::new(fake)), mono.clock());
        (Self { mono, rates }, split)
    }

    pub fn set(&self, tree: Option<f64>, host: Option<f64>) {
        *self.rates.lock().unwrap() = Rates { tree, host };
    }

    /// Moves `ms` and samples.
    pub fn step(&self, split: &mut CloneSplit, ms: f64) {
        self.mono.advance(ms);
        assert!(split.sample(), "a sample is due after {ms} ms");
    }
}

pub fn near(got: Option<f64>, want: f64) -> bool {
    got.is_some_and(|g| (g - want).abs() < 1e-9)
}

/// A private directory standing for `XDG_RUNTIME_DIR`. Removed on drop.
pub struct Runtime(pub PathBuf);

impl Runtime {
    pub fn new(label: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "squeal-hc-{label}-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        Self(fs::canonicalize(&path).unwrap())
    }

    pub fn env(&self) -> HostEnv {
        HostEnv {
            xdg_runtime_dir: Some(self.0.to_string_lossy().into_owned()),
            xdg_config_home: None,
            home: None,
        }
    }

    pub fn pool(&self) -> PathBuf {
        self.0.join("squeal")
    }

    /// The mark file's `cores`, `None` when absent or without them.
    pub fn cores(&self, id: &str) -> Option<f64> {
        let path = self
            .pool()
            .join(squeal_presence::host::pool::mark_file(&id.into()));
        let text = fs::read_to_string(path).ok()?;
        squeal_presence::host::pool::PoolMark::parse(&text)?.cores
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// The driver's wall clock (epoch ms), moved by the test.
#[derive(Clone)]
pub struct Wall(Arc<AtomicI64>);

impl Wall {
    pub fn new() -> Self {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_millis() as i64;
        Self(Arc::new(AtomicI64::new(now)))
    }
    pub fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
    pub fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

pub fn driver(wall: &Wall) -> HostPools {
    let w = wall.clone();
    HostPools::new(
        squeal_presence::host::uid(),
        std::process::id(),
        Box::new(move || w.now()),
    )
}

/// 16 CPUs (ceiling 12), 15 slots: a backlog look's grant is 12 less the
/// gated cores, so 4 cores grant 8, 6 grant 6 and 8 grant 4.
pub fn config(id: &str) -> Config {
    Config {
        id: id.into(),
        host_slots: 15,
        cpus: 16,
        background_share: 0.75,
        project: None,
        log: false,
    }
}

pub fn backlog(want: usize) -> Ask {
    Ask {
        want,
        lane: Lane::Fast,
        least: 1,
        kind: Kind::Backlog,
    }
}

pub fn checkpoint(want: usize) -> Ask {
    Ask {
        want,
        lane: Lane::Fast,
        least: 1,
        kind: Kind::Checkpoint,
    }
}

/// The grant staged, 0 when busy; panics on a failure.
pub fn grant(got: Acquired) -> usize {
    match got {
        Acquired::Staged { grant, .. } => grant,
        Acquired::Busy { .. } => 0,
        Acquired::Failed(f) => panic!("{f:?}"),
    }
}

pub fn lease(got: Acquired) -> (squeal_daemon::host_pool::Lease, usize) {
    match got {
        Acquired::Staged { lease, grant, .. } => (lease, grant),
        other => panic!("expected a grant, got {other:?}"),
    }
}
