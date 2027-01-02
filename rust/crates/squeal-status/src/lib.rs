//! Pathless `squeal status --json` (spec 032 D10, Slice 1b, row 032-08): the snapshot
//! `readStatus` builds (`src/core/status/snapshot.ts`), assembled from the section crates of
//! Waves 2b and 2c in `snapshot()`'s key order inside one read of the main store
//! ([`squeal_store::read`], retried while busy as `CLI_READ_RETRY_MS`), then
//! `statusSnapshotJson`'s leave-outs. Every input the section crates take as plain data comes
//! from its real source here: the policy of each worktree root (read once per read), the
//! presence daemon view and its lock probe, the identity, the host probes and load, the
//! claimant, the collation, the clock and the shell's session. `NOTES.md` records the decisions
//! and the gaps.

pub mod harness;
mod json;
pub mod notice;
pub mod open;
mod policy;
pub mod scratch;
mod snapshot;
pub mod text;
mod text_view;
pub mod timing;
mod unknown;

use std::path::Path;

use squeal_code::Collation;
use squeal_json::{JsString, Object, Value};
use squeal_keys::volatile::{TempRoots, VtPattern};
use squeal_states::FingerprintRules;
pub use squeal_states::Queue;
use squeal_store::repos::wait_consumer;
use squeal_text::work::next_step_text::posix_relative;

pub use json::status_snapshot_json;
pub use policy::{Policies, runtime_signature};
pub use snapshot::ImportsDetail;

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
    /// The caller's home fallback when HOME is unset or empty.
    pub home_dir: &'a dyn Fn() -> String,
    /// D19: called once with the policy root after a successful read, only on a mismatch.
    pub pinned_node: &'a dyn Fn(&Path) -> std::io::Result<squeal_worktree::PinnedNode>,
    /// The caller's real uid, for slot paths and private-directory checks.
    pub uid: u32,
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
/// available, 1 not). `imports`: `importsDetail(full, false)`, which only `--full` moves.
pub fn status_json(request: &Request<'_>, imports: ImportsDetail) -> (Value, bool) {
    status_json_with_daemon(request, imports, &Daemon::default())
}

/// What a native daemon answered the caller. The default is a caller that found none, or did
/// not ask.
#[derive(Debug, Clone, Default)]
pub struct Daemon {
    pub heartbeat: Option<i64>,
    pub queue: Queue,
    /// One runs, but refused every question as busy (032-681).
    pub busy: bool,
    /// Test files whose imports it has not read anew since it took them from the
    /// store. Their results can be of other imports until then (032-1425).
    /// None: it did not say, which is not the same as none.
    pub unconfirmed: Option<i64>,
    /// It has listed no test file since its start, so that is each of them.
    pub unlisted: bool,
}

/// A pinned clone checkpoint can supply presence even without a legacy daemon row.
pub fn status_json_with_daemon(
    request: &Request<'_>,
    imports: ImportsDetail,
    daemon: &Daemon,
) -> (Value, bool) {
    let (result, available) = read_from(request, imports, Source::Live(daemon));
    (Value::Object(status_snapshot_json(&result)), available)
}

#[derive(Clone, Copy)]
enum Source<'a> {
    Live(&'a Daemon),
    Scratch(&'a squeal_store::layout::StorePaths, i64),
}

/// `readStatus(cwd, { now, busyRetryMs: CLI_READ_RETRY_MS, shell, imports })`.
fn read_from(request: &Request<'_>, imports: ImportsDetail, source: Source<'_>) -> (Object, bool) {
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
        imports,
    };
    let result = open::read_from(request, &owned, source);
    let available = result.get("available").and_then(Value::as_bool) == Some(true);
    (result, available)
}

/// What text `status` takes beside [`Request`].
pub struct TextRequest<'a> {
    /// `--full`, or `--notes`, which implies it.
    pub full: bool,
    /// `--notes`.
    pub all_notes: bool,
    /// This binary, which status text names where TypeScript names its bundle
    /// ([`harness::status_command`]).
    pub exe: &'a Path,
}

/// Text `squeal status` (`status` in `src/cli/main.ts` without `--json`): the no-daemon notice,
/// `formatStatus`, then the harness line; and whether the snapshot is available.
pub fn status_text(
    request: &Request<'_>,
    t: &TextRequest<'_>,
) -> Result<(String, bool), text::FormatError> {
    status_text_with_daemon(request, t, &Daemon::default())
}

/// Use the same presence evidence for the snapshot, notice and full daemon line.
pub fn status_text_with_daemon(
    request: &Request<'_>,
    t: &TextRequest<'_>,
    daemon: &Daemon,
) -> Result<(String, bool), text::FormatError> {
    let imports = ImportsDetail::of(t.full, false);
    let (result, available) = read_from(request, imports, Source::Live(daemon));
    let body = render_text(request, t, &result, available, true)?;
    Ok((body, available))
}
fn render_text(
    request: &Request<'_>,
    t: &TextRequest<'_>,
    result: &Object,
    available: bool,
    live_layout: bool,
) -> Result<String, text::FormatError> {
    let harness = live_layout
        .then(|| harness::harness_line(request.cwd, request.env, t.exe))
        .flatten();
    let command = harness::status_command(request.env, t.exe);
    let base = if available {
        let root = result
            .get("worktreeRoot")
            .and_then(Value::as_js_str)
            .cloned()
            .unwrap_or_default();
        base_of(&root, request.cwd)
    } else {
        JsString::new()
    };
    let lead = if live_layout {
        notice::status_lead(result, request.cwd, request.now, &command)
    } else {
        Default::default()
    };
    let collation = Collation::from_env(|name| (request.env)(name));
    // The strings as JavaScript holds them, lone surrogates included (review wave-3c B2).
    let collate = |a: &JsString, b: &JsString| {
        let units = |s: &JsString| s.units().collect::<Vec<u16>>();
        collation.compare_utf16(&units(a), &units(b))
    };
    let own = JsString::from(request.version);
    let options = text::FormatOptions {
        now: request.now,
        command: &command,
        full: t.full,
        all_notes: t.all_notes,
        base: Some(&base),
        locked: false,
        own: &own,
        zone: &squeal_text::zone::Local,
        collate: &collate,
    };
    let body = text::format_status(result, &options)?;
    let mut out = squeal_text::js![lead, body].to_string_lossy().into_owned();
    out.push_str(harness.as_deref().unwrap_or(""));
    Ok(out)
}

/// `baseOf(root, cwd)` (`src/cli/named-selection.ts`): the directory `status` ran in, relative
/// to the worktree root, as `/`-separated text: `""` at the root, the relative path inside it,
/// else `cwd` itself. Its real path is tried after it.
pub fn base_of(root: &JsString, cwd: &Path) -> JsString {
    let real = std::fs::canonicalize(cwd).ok();
    for base in [Some(cwd.to_path_buf()), real].into_iter().flatten() {
        let rel = posix_relative(root, &JsString::from(base.to_string_lossy().as_ref()));
        if rel.is_empty() {
            return JsString::new();
        }
        let up = rel.slice(0, 3);
        if rel != ".." && up != "../" {
            return rel;
        }
    }
    cwd.to_string_lossy().as_ref().into()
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

#[cfg(test)]
mod tests {
    use super::base_of;
    use squeal_json::JsString;
    use std::path::Path;

    fn base(root: &str, cwd: &str) -> JsString {
        base_of(&root.into(), Path::new(cwd))
    }

    #[test]
    fn base_of_is_the_cwd_inside_the_root_else_the_cwd() {
        // Paths that do not exist: the real path is not tried.
        assert_eq!(base("/nowhere/r", "/nowhere/r"), "");
        assert_eq!(base("/nowhere/r/", "/nowhere/r/./src/a/"), "src/a");
        assert_eq!(base("/nowhere/r", "/nowhere/rx"), "/nowhere/rx");
        assert_eq!(base("/nowhere/r/s", "/nowhere/r"), "/nowhere/r");
        assert_eq!(base("/nowhere/r/s", "/nowhere/r/t"), "/nowhere/r/t");
        assert_eq!(base("/nowhere/r", "/nowhere/r/..a"), "..a");
    }
}
