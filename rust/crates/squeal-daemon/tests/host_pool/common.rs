//! A private runtime directory per test, the driver over it with a clock the
//! test moves, and other holders in other processes.

use std::fs;
use std::io::{BufRead, BufReader, Lines, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

use squeal_daemon::host_pool::{Acquired, HostPools, Incarnation, Lease, Worktree};
use squeal_presence::host::HostEnv;
use squeal_presence::host::pool::{Owner, PoolDir, permit_file};
use squeal_scheduler::capacity::host::{Ask, Config, Kind, Lane, Project};

/// A private directory under the system's temporary directory standing for
/// `XDG_RUNTIME_DIR`; the pool is its `squeal`. Removed on drop.
pub struct Runtime(pub PathBuf);

impl Runtime {
    pub fn new(label: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "squeal-hp-{label}-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        Self(fs::canonicalize(&path).unwrap())
    }

    /// The worktree environment naming this runtime directory (032 D14).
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

    pub fn permit(&self, index: usize) -> PathBuf {
        self.pool().join(permit_file(index))
    }

    pub fn mark_path(&self, id: &str) -> PathBuf {
        self.pool()
            .join(squeal_presence::host::pool::mark_file(&id.into()))
    }
}

impl Drop for Runtime {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn uid() -> u32 {
    squeal_presence::host::uid()
}

pub fn wall_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// A wall clock that starts now and moves only when the test moves it, by
/// less than the 30 s a mark stays fresh.
#[derive(Clone)]
pub struct Clock(Arc<AtomicI64>);

impl Clock {
    pub fn new() -> Self {
        Self(Arc::new(AtomicI64::new(wall_ms())))
    }
    pub fn now(&self) -> i64 {
        self.0.load(Ordering::SeqCst)
    }
    pub fn advance(&self, ms: i64) {
        self.0.fetch_add(ms, Ordering::SeqCst);
    }
}

pub fn driver(clock: &Clock) -> HostPools {
    let c = clock.clone();
    HostPools::new(uid(), std::process::id(), Box::new(move || c.now()))
}

/// The driver on the real wall clock, beside processes that read it too.
pub fn real_driver() -> HostPools {
    HostPools::new(uid(), std::process::id(), Box::new(wall_ms))
}

pub fn config(id: &str, slots: usize) -> Config {
    Config {
        id: id.into(),
        host_slots: slots,
        cpus: 8,
        background_share: 0.75,
        project: None,
        log: false,
    }
}

pub fn in_project(mut c: Config, project: &str, slots: usize) -> Config {
    c.project = Some(Project {
        id: project.into(),
        slots,
    });
    c
}

/// A root without CPU sources (no gate, as on macOS).
pub fn worktree(rt: &Runtime, config: Config) -> Worktree {
    Worktree {
        env: rt.env(),
        config,
        tree: None,
        host: None,
    }
}

pub fn ask(want: usize, least: usize, kind: Kind) -> Ask {
    Ask {
        want,
        lane: Lane::Fast,
        least,
        kind,
    }
}

pub fn checkpoint(want: usize) -> Ask {
    ask(want, 1, Kind::Checkpoint)
}

/// The staged lease and grant, or a panic naming what came instead.
pub fn staged(got: Acquired) -> (Lease, usize) {
    match got {
        Acquired::Staged { lease, grant, .. } => (lease, grant),
        other => panic!("expected a grant, got {other:?}"),
    }
}

pub fn busy(got: &Acquired) -> bool {
    matches!(got, Acquired::Busy { .. })
}

pub fn register(pools: &mut HostPools, rt: &Runtime, config: Config) -> Incarnation {
    pools.register(worktree(rt, config)).unwrap()
}

/// The mark file's JSON, `None` when absent.
pub fn mark_json(rt: &Runtime, id: &str) -> Option<squeal_json::Value> {
    let text = fs::read_to_string(rt.mark_path(id)).ok()?;
    Some(squeal_json::parse(&text).unwrap())
}

/// Another process: this binary's `host_pool_child`, or `node ts_pool.mjs`.
pub struct Child {
    child: std::process::Child,
    lines: Lines<BufReader<ChildStdout>>,
}

impl Child {
    fn spawn(mut command: Command) -> Self {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let lines = BufReader::new(child.stdout.take().unwrap()).lines();
        Child { child, lines }
    }

    /// This binary holding (`hold`) or probing (`probe`) `indices` of `dir`.
    pub fn rust(mode: &str, dir: &Path, indices: &[usize]) -> Self {
        let list: Vec<String> = indices.iter().map(usize::to_string).collect();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "host_pool_child", "--ignored", "--nocapture"])
            .env("SQUEAL_HP_CHILD", mode)
            .env("SQUEAL_HP_DIR", dir)
            .env("SQUEAL_HP_INDICES", list.join(","));
        Self::spawn(command)
    }

    /// `node ts_pool.mjs <args>` with `SQUEAL_NODE`.
    pub fn ts(args: &[&str]) -> Self {
        let node = std::env::var_os("SQUEAL_NODE")
            .expect("the ts tests need SQUEAL_NODE, a Node 22.19 or later");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host_pool/ts_pool.mjs");
        let mut command = Command::new(node);
        command
            .env_clear()
            .arg("--disable-warning=ExperimentalWarning")
            .arg(script)
            .args(args);
        Self::spawn(command)
    }

    /// The next line that starts with `prefix` (the harness prints others).
    pub fn expect(&mut self, prefix: &str) -> String {
        for line in self.lines.by_ref() {
            let line = line.unwrap();
            if line.starts_with(prefix) {
                return line;
            }
        }
        panic!("the child exited before it said {prefix:?}");
    }

    pub fn say(&mut self, line: &str) {
        let stdin = self.child.stdin.as_mut().unwrap();
        writeln!(stdin, "{line}").unwrap();
        stdin.flush().unwrap();
    }

    /// Ends it as a SIGKILL does, and reaps it.
    pub fn kill(mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }

    /// Closes its stdin and waits for a clean exit.
    pub fn finish(mut self) {
        drop(self.child.stdin.take());
        let status = self.child.wait().unwrap();
        assert!(status.success(), "the child failed: {status}");
    }
}

/// Holds permits `indices` of the runtime's pool in another process.
pub fn hold_elsewhere(rt: &Runtime, indices: &[usize]) -> Child {
    let mut child = Child::rust("hold", &rt.pool(), indices);
    assert_eq!(child.expect("held"), "held");
    child
}

/// Which of `indices` another process finds held.
pub fn busy_elsewhere(rt: &Runtime, indices: &[usize]) -> Vec<usize> {
    let mut child = Child::rust("probe", &rt.pool(), indices);
    let line = child.expect("busy:");
    child.finish();
    let list = line.trim_start_matches("busy:");
    list.split(',')
        .filter(|s| !s.is_empty())
        .map(|s| s.parse().unwrap())
        .collect()
}

/// `host_pool_child`: `hold` takes every index and keeps them until stdin
/// closes, saying `held`; `probe` takes and closes each, saying which were busy.
pub fn child_main() {
    let (Ok(mode), Ok(dir), Ok(list)) = (
        std::env::var("SQUEAL_HP_CHILD"),
        std::env::var("SQUEAL_HP_DIR"),
        std::env::var("SQUEAL_HP_INDICES"),
    ) else {
        return;
    };
    let pool = PoolDir::prepare(Path::new(&dir), uid()).unwrap();
    let owner = Owner {
        pid: std::process::id(),
        worktree_id: "elsewhere".into(),
    };
    let mut held = Vec::new();
    let mut busy = Vec::new();
    for index in list.split(',').filter(|s| !s.is_empty()) {
        let index: usize = index.parse().unwrap();
        match pool.take(index, &owner, &wall_ms).unwrap() {
            Some(permit) => held.push(permit),
            None => busy.push(index.to_string()),
        }
    }
    if mode == "hold" {
        assert!(busy.is_empty(), "the holder found {busy:?} busy");
        println!("held");
        std::io::stdout().flush().unwrap();
        let mut rest = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut rest);
    } else {
        drop(held);
        println!("busy:{}", busy.join(","));
        std::io::stdout().flush().unwrap();
        return;
    }
    drop(held);
}
