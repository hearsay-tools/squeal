//! A private HOME with its personal settings, stable 0.1.812's committed CLI
//! beside the Rust binary, and the waits, locks and holders the cases share.
use super::super::binary;
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Child, Command, Output, Stdio},
    time::{Duration, Instant},
};

fn bundle() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugins/claude-code/dist/cli/squeal.mjs")
}

pub fn cpus() -> usize {
    squeal_presence::host::host_load().cpus.max(1) as usize
}

/// The default host slots with no or malformed settings.
pub fn default_slots() -> usize {
    cpus().saturating_sub(1).max(1)
}

pub struct Home(tempfile::TempDir);
impl Home {
    pub fn new() -> Self {
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o700)).unwrap();
        fs::create_dir_all(dir.path().join(".config/squeal")).unwrap();
        Self(dir)
    }
    pub fn path(&self) -> PathBuf {
        self.0.path().canonicalize().unwrap()
    }
    pub fn config(&self) -> PathBuf {
        self.path().join(".config/squeal/config.json")
    }
    pub fn write(&self, text: &str) {
        fs::write(self.config(), text).unwrap();
    }
    pub fn rust(&self) -> Command {
        binary(&self.path())
    }
    /// Stable 0.1.812's CLI, as committed, on the `node` the PATH names.
    pub fn stable(&self) -> Command {
        let mut cmd = Command::new("node");
        cmd.current_dir(self.path())
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("HOME", self.path())
            .env("TMPDIR", self.path())
            .env("XDG_RUNTIME_DIR", self.path())
            .arg(bundle());
        cmd
    }
    pub fn pool(&self) -> PathBuf {
        self.path().join("squeal")
    }
    pub fn marks(&self) -> Vec<squeal_json::Value> {
        let Ok(dir) = fs::read_dir(self.pool()) else {
            return vec![];
        };
        dir.flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("pool.mark."))
            .filter_map(|e| fs::read_to_string(e.path()).ok())
            .filter_map(|s| squeal_json::parse(&s).ok())
            .collect()
    }
    /// No lock file in the pool is held, and no mark is left.
    pub fn assert_released(&self) {
        super::super::wait(|| self.marks().is_empty());
        for entry in fs::read_dir(self.pool()).unwrap().flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.ends_with(".lock") {
                assert!(!held(&entry.path()), "{name} still held");
            }
        }
    }
}

/// The permit number and the `of N` of the start line `squeal exec` prints once it
/// holds a permit.
pub fn permit(out: &Output) -> (usize, usize) {
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let tail = err
        .split_once("with host permit ")
        .unwrap_or_else(|| panic!("no start line: {err}"))
        .1;
    let (number, tail) = tail.split_once(" of ").unwrap();
    (
        number.parse().unwrap(),
        tail.split(';').next().unwrap().parse().unwrap(),
    )
}

/// The `of N` of the start line.
pub fn slots(out: &Output) -> usize {
    permit(out).1
}

/// Waits at most `bound` for the child, then kills it: `None` when it did not end.
pub fn within(mut child: Child, bound: Duration) -> Option<Output> {
    let by = Instant::now() + bound;
    while Instant::now() < by {
        if child.try_wait().unwrap().is_some() {
            return Some(child.wait_with_output().unwrap());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let _ = child.kill();
    let _ = child.wait();
    None
}

/// Whether another process holds the lock file: an exclusive transaction fails at once.
pub fn held(lock: &Path) -> bool {
    let db = rusqlite::Connection::open(lock).unwrap();
    db.busy_timeout(Duration::ZERO).unwrap();
    db.execute_batch("BEGIN EXCLUSIVE; ROLLBACK").is_err()
}

/// A held command that ends, so its wrapper releases normally, once its flag file is gone.
/// Stable's `hold` leaves its child running when the wrapper itself gets SIGTERM, so the
/// holders here are released by their command, never by a signal. It records its pid.
pub const HOLD: &str = r#"echo $$ > "$0.pid"; while [ -e "$0" ]; do sleep 0.1; done"#;

pub fn release(flag: &Path) {
    let _ = fs::remove_file(flag);
}

/// The pid the held command recorded, once it has.
pub fn pid_of(flag: &Path) -> Option<i64> {
    fs::read_to_string(flag.with_extension("pid"))
        .ok()
        .and_then(|s| s.trim().parse().ok())
}

/// The command's process is gone: no holder outlives the test.
pub fn ended(flag: &Path) -> bool {
    let pid = fs::read_to_string(flag.with_extension("pid")).unwrap();
    !Command::new("kill")
        .args(["-0", pid.trim()])
        .stderr(Stdio::null())
        .status()
        .unwrap()
        .success()
}

/// Releases and then kills what is left on the way out, so a failed assertion leaks no holder.
pub struct Reap(pub Vec<Child>, pub Vec<PathBuf>);
impl Drop for Reap {
    fn drop(&mut self) {
        self.1.iter().for_each(|f| release(f));
        let by = Instant::now() + Duration::from_secs(3);
        for child in &mut self.0 {
            while Instant::now() < by && child.try_wait().ok().flatten().is_none() {
                std::thread::sleep(Duration::from_millis(20));
            }
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// Two stable 0.1.812 `hold` commands holding permits 0 and 1 in `home`.
pub fn two_stable_holders(home: &Home) -> Reap {
    let mut reap = Reap(vec![], vec![]);
    for tag in ["1", "2"] {
        let flag = home.path().join(format!("hold-{tag}"));
        fs::write(&flag, "").unwrap();
        reap.1.push(flag.clone());
        let child = home
            .stable()
            .args(["hold", "--", "sh", "-c", HOLD])
            .arg(&flag)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        reap.0.push(child);
        super::super::wait(|| {
            home.marks()
                .iter()
                .filter(|m| m["grant"] == 1 && m["kind"] == "exec")
                .count()
                == reap.0.len()
        });
    }
    let mut indexes: Vec<_> = home
        .marks()
        .iter()
        .map(|m| m["permitIndex"].as_i64())
        .collect();
    indexes.sort();
    assert_eq!(indexes, [Some(0), Some(1)]);
    assert!(held(&home.pool().join("pool.0.lock")) && held(&home.pool().join("pool.1.lock")));
    reap
}

/// Releases every holder in `reap`, checks each ended cleanly and that no
/// held command outlived its wrapper.
pub fn finish_holders(mut reap: Reap) {
    reap.1.iter().for_each(|f| release(f));
    for child in reap.0.drain(..) {
        let out = within(child, Duration::from_secs(10)).expect("holder did not end");
        assert_eq!(out.status.code(), Some(0), "{out:?}");
    }
    assert!(
        reap.1.iter().all(|f| ended(f)),
        "a held command outlived its wrapper"
    );
}

/// A large valid file with a real number spelling: stable keeps 2.
pub fn large_two_point_zero() -> String {
    format!(
        r#"{{"pad":"{}","capacity":{{"hostSlots":2.0}}}}"#,
        "a".repeat(1 << 21)
    )
}
