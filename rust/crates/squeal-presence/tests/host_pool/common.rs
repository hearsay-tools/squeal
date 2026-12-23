//! Temporary pool directories and holders in other processes: this test binary run again
//! (`pool_child`) or TypeScript's code under Node (`ts.mjs`).

use std::fs;
use std::io::{BufRead, BufReader, Lines, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};

use squeal_presence::host::pool::{Owner, PoolDir, take_permit};

/// A private directory (mode 0700) under the system's temporary directory, removed on drop.
pub struct TempDir(pub PathBuf);

impl TempDir {
    pub fn new(label: &str) -> Self {
        static COUNT: AtomicUsize = AtomicUsize::new(0);
        let name = format!(
            "squeal-pool-{label}-{}-{}",
            std::process::id(),
            COUNT.fetch_add(1, Ordering::Relaxed)
        );
        let path = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        Self(fs::canonicalize(&path).unwrap())
    }

    /// The pool directory `squeal` in it, prepared.
    pub fn pool(&self) -> PoolDir {
        PoolDir::prepare(&self.0.join("squeal"), uid()).unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

pub fn uid() -> u32 {
    squeal_presence::host::uid()
}

pub fn owner(worktree_id: &str) -> Owner {
    Owner {
        pid: std::process::id(),
        worktree_id: worktree_id.to_owned(),
    }
}

/// The wall clock in epoch milliseconds.
pub fn wall_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis() as i64
}

/// The `holder` rows of permit `path`, read through SQLite's `immutable` URI: never a raw open
/// of a permit this process may hold.
pub fn holder_rows(path: &Path) -> i64 {
    let uri = format!("file:{}?immutable=1", path.display());
    let conn = rusqlite::Connection::open_with_flags(
        uri,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
    .unwrap();
    conn.query_row("SELECT count(*) FROM holder", [], |r| r.get(0))
        .unwrap()
}

/// Another process: this test binary's `pool_child`, or `node ts.mjs`.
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

    /// This binary's `pool_child` with `mode` on `path`.
    pub fn rust(mode: &str, path: &Path, worktree_id: &str) -> Self {
        let mut command = Command::new(std::env::current_exe().unwrap());
        command
            .args(["--exact", "pool_child", "--ignored", "--nocapture"])
            .env("SQUEAL_POOL_CHILD", mode)
            .env("SQUEAL_POOL_PATH", path)
            .env("SQUEAL_POOL_WORKTREE", worktree_id);
        Self::spawn(command)
    }

    /// `node ts.mjs <args>` with `SQUEAL_NODE`.
    pub fn ts(args: &[&str]) -> Self {
        let node = std::env::var_os("SQUEAL_NODE")
            .expect("the ts tests need SQUEAL_NODE, a Node 22.19 or later");
        let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/host_pool/ts.mjs");
        let mut command = Command::new(node);
        command
            .env_clear()
            .arg("--disable-warning=ExperimentalWarning")
            .arg(script)
            .args(args);
        Self::spawn(command)
    }

    /// The next line that is one of `words` (the test harness prints others).
    pub fn expect(&mut self, words: &[&str]) -> String {
        for line in self.lines.by_ref() {
            let line = line.unwrap();
            if words.contains(&line.as_str()) || words.is_empty() {
                return line;
            }
        }
        panic!("the child exited before it said one of {words:?}");
    }

    /// The child's next output line.
    pub fn line(&mut self) -> String {
        self.expect(&[])
    }

    pub fn pid(&self) -> u32 {
        self.child.id()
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

/// Holds `path` in another process (this binary) until dropped through [`Child::finish`].
pub fn hold_elsewhere(path: &Path, worktree_id: &str) -> Child {
    let mut child = Child::rust("hold", path, worktree_id);
    assert_eq!(child.expect(&["held", "busy"]), "held");
    child
}

/// Whether another process (this binary) finds `path` busy (`true`) or takes it (`false`).
pub fn busy_elsewhere(path: &Path) -> bool {
    let mut child = Child::rust("probe", path, "probe");
    let word = child.expect(&["busy", "took"]);
    child.finish();
    word == "busy"
}

/// `pool_child`: `hold` keeps the permit until stdin closes; `probe` takes and closes it once.
pub fn child_main() {
    let (Ok(mode), Ok(path), Ok(worktree)) = (
        std::env::var("SQUEAL_POOL_CHILD"),
        std::env::var("SQUEAL_POOL_PATH"),
        std::env::var("SQUEAL_POOL_WORKTREE"),
    ) else {
        return;
    };
    let held = take_permit(Path::new(&path), &owner(&worktree), &wall_ms).unwrap();
    let word = match (&held, mode.as_str()) {
        (None, _) => "busy",
        (Some(_), "hold") => "held",
        (Some(_), _) => "took",
    };
    println!("{word}");
    std::io::stdout().flush().unwrap();
    if mode == "hold" && held.is_some() {
        let mut rest = String::new();
        let _ = std::io::Read::read_to_string(&mut std::io::stdin(), &mut rest);
    }
    drop(held);
}
