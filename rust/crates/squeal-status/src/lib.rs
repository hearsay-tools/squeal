//! Pathless `squeal status --json` (spec 032 D10, Slice 1b, row 032-08): the snapshot
//! `readStatus` builds (`src/core/status/snapshot.ts`), assembled from the section crates of
//! Waves 2b and 2c in `snapshot()`'s key order inside one read of the main store
//! ([`squeal_store::read`], retried while busy as `CLI_READ_RETRY_MS`), then
//! `statusSnapshotJson`'s leave-outs. Every input the section crates take as plain data comes
//! from its real source here: the policy of each worktree root (read once per read), the
//! presence daemon view and its lock probe, the identity, the host probes and load, the
//! claimant, the collation, the clock and the shell's session. `NOTES.md` records the decisions
//! and the gaps.

mod json;
pub mod open;
mod policy;
mod snapshot;
mod unknown;

use std::path::Path;

use squeal_code::Collation;
use squeal_json::{JsString, Value};
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_states::FingerprintRules;
use squeal_store::repos::wait_consumer;

pub use json::status_snapshot_json;
pub use policy::Policies;

/// What `status --json` reads beside the stores.
pub struct Request<'a> {
    /// The directory the command runs in.
    pub cwd: &'a Path,
    /// The read's clock, epoch milliseconds (`SQUEAL_TEST_NOW_MS` when pinned).
    pub now: f64,
    /// The real clock, which TypeScript's lint block reads whatever the pinned one says.
    pub wall_ms: f64,
    /// One environment variable, `None` when unset.
    pub env: &'a dyn Fn(&str) -> Option<String>,
    /// This binary's version (`squealVersion()`).
    pub version: &'a str,
}

/// An error TypeScript throws while it builds the snapshot; `readOnce` catches it and prints
/// `store unreadable: ${String(error)}`.
#[derive(Debug)]
pub enum Thrown {
    /// A file that exists and cannot be read (`readGitHead`, `worktreeIdFor`).
    Io(std::io::Error),
    /// A policy whose facts cannot be computed (a slow glob that does not compile).
    Policy(JsString),
}

/// `statusSnapshotJson(readStatus(cwd, ...))` and whether it is available (the exit code: 0
/// available, 1 not).
pub fn status_json(request: &Request<'_>) -> (Value, bool) {
    let shell = wait_consumer(|name| (request.env)(name));
    let collation = Collation::from_env(|name| (request.env)(name));
    let policies = Policies::default();
    let fingerprint = fingerprint_rules(request.env);
    let owned = open::ReadsOwned {
        now: request.now,
        wall_ms: request.wall_ms,
        shell: &shell,
        collation: &collation,
        policies: &policies,
        fingerprint: &fingerprint,
        version: request.version,
    };
    let result = open::read_status(request, &owned);
    let available = result.get("available").and_then(Value::as_bool) == Some(true);
    (Value::Object(status_snapshot_json(&result)), available)
}

/// The fingerprint rules TypeScript's process reads: its temp roots (`os.tmpdir()` without
/// trailing slashes, its real path, `/tmp`) and, of the terminal-control patterns, the current
/// Node's (24.21 and later, the development Node 26). Which pattern a Rust daemon uses is open
/// (spec 032, "Open questions", Wave 1 review B4).
fn fingerprint_rules(env: &dyn Fn(&str) -> Option<String>) -> FingerprintRules {
    let set = |name: &str| env(name).filter(|v| !v.is_empty());
    let dir = set("TMPDIR")
        .or_else(|| set("TMP"))
        .or_else(|| set("TEMP"))
        .unwrap_or_else(|| "/tmp".to_owned());
    let dir = dir.trim_end_matches('/').to_owned();
    let real = std::fs::canonicalize(&dir)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| dir.clone());
    FingerprintRules {
        roots: TempRoots::new(&[dir, real, "/tmp".to_owned()]),
        vt: VtPattern::Node24_21,
    }
}
