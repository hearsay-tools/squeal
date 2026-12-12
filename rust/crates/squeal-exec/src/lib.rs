//! One bounded command collector for every subprocess the Rust core runs where TypeScript calls
//! Node's `child_process` (review wave-3c B3). A caller states which Node call it mirrors
//! ([`Node`]), its `timeout` and `maxBuffer`, and whether stderr is read; [`collect`] runs the
//! command without a shell, with the exact argv and environment, and [`Collected::output`] gives
//! the stdout that Node call would have handed back, or `None` where it fails.
//!
//! What the three Node calls do, measured on Node 26 (`NOTES.md`):
//!
//! | | `maxBuffer` counts | past it | deadline: `SIGTERM` to a running child, then its exit |
//! |---|---|---|---|
//! | `execFile` (`encoding: "utf8"`) | each stream, as decoded UTF-8 bytes (an incomplete sequence at the end is one U+FFFD) | error | no error on exit 0: the output read by the deadline; else error |
//! | `execFileSync` | stdout and stderr together, raw bytes | throws | throws (`ETIMEDOUT`) |
//! | `spawnSync` | stdout and stderr together, raw bytes | `ENOBUFS`, `status` of the exit | `ETIMEDOUT`, `status` of the exit |
//!
//! At the deadline or past the limit the collector closes its pipe ends at once, so a
//! grandchild that inherited a pipe never holds the caller and a later write by the child fails.
//! A child already gone keeps its exit; a running one gets `SIGTERM`, and its exit is waited
//! for without bound, as Node waits: a child that ignores `SIGTERM` holds both (`NOTES.md`).

mod collect;
mod utf8;

use std::ffi::OsStr;
use std::path::Path;
use std::time::Duration;

pub use collect::collect;

/// The Node call a caller mirrors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Node {
    /// `execFile(command, args, { encoding: "utf8", timeout, maxBuffer }, callback)`: the
    /// callback's `stdout` when its `error` is `null`.
    ExecFile,
    /// `execFileSync(...)`: its return value; any error throws.
    ExecFileSync,
    /// `spawnSync(...)` read as `result.status === 0 ? result.stdout : null`, whatever
    /// `result.error` says.
    SpawnSyncStatus,
}

/// Node's default `maxBuffer` for `execFile` and `spawnSync`: 1 MiB.
pub const NODE_MAX_BUFFER: u64 = 1024 * 1024;

/// How a caller runs its command.
#[derive(Debug, Clone, Copy)]
pub struct Policy {
    pub node: Node,
    /// `timeout`: past it reading stops and a running command is sent `SIGTERM`.
    pub timeout: Duration,
    /// `maxBuffer`, counted as [`Node`] counts it.
    pub max_buffer: u64,
    /// Whether stderr is piped and counted (`stdio` `"pipe"`, Node's default) or `"ignore"`d.
    pub read_stderr: bool,
}

impl Policy {
    /// `execFile` with `encoding: "utf8"`, the given `timeout` and Node's default `maxBuffer`.
    pub const fn exec_file(timeout: Duration) -> Self {
        Self {
            node: Node::ExecFile,
            timeout,
            max_buffer: NODE_MAX_BUFFER,
            read_stderr: true,
        }
    }

    /// `spawnSync` with the given `timeout` and Node's default `maxBuffer`, every stream piped.
    pub const fn spawn_sync(timeout: Duration) -> Self {
        Self {
            node: Node::SpawnSyncStatus,
            timeout,
            max_buffer: NODE_MAX_BUFFER,
            read_stderr: true,
        }
    }

    /// `execFileSync` with `stdio: ["ignore", "pipe", "ignore"]`.
    pub const fn exec_file_sync_stdout(timeout: Duration, max_buffer: u64) -> Self {
        Self {
            node: Node::ExecFileSync,
            timeout,
            max_buffer,
            read_stderr: false,
        }
    }
}

/// The environment the command gets.
#[derive(Debug, Clone, Copy)]
pub enum Env<'a> {
    /// This process's, with `set` added or replaced and `remove` taken out
    /// (`{ ...process.env, ...set }` with `delete env[name]`); Node's default is `set` and
    /// `remove` empty.
    Inherit {
        set: &'a [(&'a str, &'a str)],
        remove: &'a [&'a str],
    },
    /// Exactly these variables, no other.
    Exact(&'a [(&'a OsStr, &'a OsStr)]),
}

/// One command: a program found as `execvp` finds it (no shell), its arguments as given, the
/// directory it runs in (`None`: this process's) and its environment. Stdin is `/dev/null`.
#[derive(Debug, Clone, Copy)]
pub struct Call<'a> {
    pub program: &'a OsStr,
    pub args: &'a [&'a OsStr],
    pub cwd: Option<&'a Path>,
    pub env: Env<'a>,
}

impl<'a> Call<'a> {
    /// `program` with `args`, this process's directory and environment.
    pub fn new(program: &'a str, args: &'a [&'a OsStr]) -> Self {
        Self {
            program: OsStr::new(program),
            args,
            cwd: None,
            env: Env::Inherit {
                set: &[],
                remove: &[],
            },
        }
    }
}

/// How the command ended: the collector always waits for its exit, as Node does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// It exited with this code, on its own or after the collector's `SIGTERM`.
    Exited(i32),
    /// A signal ended it (the collector's `SIGTERM`, or any other).
    Signalled,
}

/// What [`collect`] read: every byte of stdout and stderr up to where it stopped reading.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Collected {
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    pub ended: Ended,
    /// The deadline passed before every stream closed.
    pub timed_out: bool,
    /// A stream went past `maxBuffer`.
    pub overflowed: bool,
    /// The collector sent `SIGTERM`: the child still ran when the deadline passed or the
    /// output went past the limit.
    pub terminated: bool,
}

impl Collected {
    /// The stdout `policy.node` hands back; `None` where it fails (see the module's table).
    pub fn output(&self, node: Node) -> Option<&[u8]> {
        let exited_zero = self.ended == Ended::Exited(0);
        let ok = match node {
            // `error` is `null` on exit 0, even after the timeout's `SIGTERM`.
            Node::ExecFile => exited_zero && !self.overflowed,
            // Any `error` (`ENOBUFS`, `ETIMEDOUT`) throws.
            Node::ExecFileSync => exited_zero && !self.overflowed && !self.timed_out,
            // `status === 0` alone: an exit 0 after `ENOBUFS` or `ETIMEDOUT` answers.
            Node::SpawnSyncStatus => exited_zero,
        };
        ok.then_some(self.stdout.as_slice())
    }
}

/// [`collect`] then [`Collected::output`], decoded as `utf8` (invalid bytes become U+FFFD);
/// `None` also when the program cannot be started.
pub fn output_text(call: &Call<'_>, policy: &Policy) -> Option<String> {
    let collected = collect(call, policy).ok()?;
    let bytes = collected.output(policy.node)?;
    Some(String::from_utf8_lossy(bytes).into_owned())
}
