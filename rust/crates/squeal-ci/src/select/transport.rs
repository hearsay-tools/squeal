//! Git for D13/D14. The shared reader/writer needs raw bytes, stdin and
//! partial porcelain even when one update failed. Unlike the CLI's Node
//! execFile collector, these calls have a hard kill deadline.
use squeal_json::Value;
use std::{
    env,
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
pub(crate) const REMOVE: &[&str] = &[
    "GIT_DIR",
    "GIT_WORK_TREE",
    "GIT_INDEX_FILE",
    "GIT_COMMON_DIR",
    "GIT_OBJECT_DIRECTORY",
];

fn ssh_command(root: &Path) -> Option<String> {
    let command = if let Some(own) = env::var("GIT_SSH_COMMAND").ok().filter(|s| !s.is_empty()) {
        own
    } else if env::var_os("GIT_SSH").is_some_and(|s| !s.is_empty()) {
        return None;
    } else {
        bytes(root, &["config", "--get", "core.sshCommand"], 5, false)
            .ok()
            .map(|b| String::from_utf8_lossy(&b).trim_end().to_owned())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "ssh".into())
    };
    Some(format!("{command} -o BatchMode=yes -o ConnectTimeout=3"))
}

pub(crate) const NAME: &str = "squeal-results.json.gz";
pub(crate) fn sha(s: &str) -> bool {
    matches!(s.len(), 40 | 64)
        && s.bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}
pub(crate) fn carry(b: &Value) -> bool {
    b["header"]
        .get("carry")
        .is_some_and(|c| c.as_bool() != Some(false))
}

pub(crate) struct Answer {
    pub stdout: Vec<u8>,
    pub error: Option<String>,
}
impl Answer {
    pub fn success(self) -> Result<Vec<u8>, String> {
        match self.error {
            Some(e) => Err(e),
            None => Ok(self.stdout),
        }
    }
}

pub(crate) fn bytes(
    root: &Path,
    args: &[&str],
    seconds: u64,
    network: bool,
) -> Result<Vec<u8>, String> {
    call(root, args, seconds, network, None, &[])?.success()
}

fn reader(mut stream: impl Read + Send + 'static) -> mpsc::Receiver<std::io::Result<Vec<u8>>> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let result = stream.read_to_end(&mut bytes).map(|_| bytes);
        let _ = tx.send(result);
    });
    rx
}

pub(crate) fn call(
    root: &Path,
    args: &[&str],
    seconds: u64,
    network: bool,
    input: Option<&[u8]>,
    env: &[(String, String)],
) -> Result<Answer, String> {
    let mut command = Command::new("git");
    command
        .current_dir(root)
        .args(args)
        .env("GIT_OPTIONAL_LOCKS", "0");
    for key in REMOVE {
        command.env_remove(key);
    }
    if network {
        command.env("GIT_TERMINAL_PROMPT", "0");
        if let Some(ssh) = ssh_command(root) {
            command.env("GIT_SSH_COMMAND", ssh);
        }
    }
    for (key, value) in env {
        command.env(key, value);
    }
    let deadline = Instant::now() + Duration::from_secs(seconds);
    let mut child = command
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    let out = reader(child.stdout.take().expect("piped stdout"));
    let err = reader(child.stderr.take().expect("piped stderr"));
    let writer = input.map(|data| {
        let mut stdin = child.stdin.take().expect("piped stdin");
        let data = data.to_owned();
        thread::spawn(move || stdin.write_all(&data))
    });
    let timeout = || format!("stopped after {seconds} s");
    let receive = |rx: mpsc::Receiver<std::io::Result<Vec<u8>>>| {
        rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .map_err(|_| timeout())?
            .map_err(|e| e.to_string())
    };
    let result = (|| {
        let stdout = receive(out)?;
        let stderr = receive(err)?;
        loop {
            if let Some(status) = child.try_wait().map_err(|e| e.to_string())? {
                return Ok((stdout, stderr, status));
            }
            if Instant::now() >= deadline {
                return Err(timeout());
            }
            thread::sleep(Duration::from_millis(1));
        }
    })();
    let (stdout, stderr, status) = result.inspect_err(|_| {
        let _ = child.kill();
        let _ = child.wait();
    })?;
    let error = if status.success() {
        if let Some(writer) = writer {
            writer
                .join()
                .map_err(|_| "could not write git input")?
                .map_err(|e| e.to_string())?;
        }
        None
    } else {
        let err = String::from_utf8_lossy(&stderr);
        Some(match err.trim().lines().next() {
            Some(line) => line.trim_start_matches("fatal: ").to_owned(),
            None => status
                .code()
                .map_or_else(|| "git exited null".into(), |n| format!("git exited {n}")),
        })
    };
    Ok(Answer { stdout, error })
}
