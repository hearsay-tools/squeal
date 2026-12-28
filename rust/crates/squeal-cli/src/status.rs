//! Pathless `squeal status [--full] [--notes] [--json]` (spec 032 D10; rows 032-08, 032-22), as
//! `status` in `src/cli/main.ts` answers it: `--json` prints `statusSnapshotJson(readStatus(...))`;
//! the text form leads with the no-daemon notice, then `formatStatus`, then the harness line.
//! Exit 0 when the store answered and 1 when it did not. `timedStatus` wraps both: a call slower
//! than 5 s leaves its timing record (`squeal_status::timing`).
//!
//! Interactive reads live in `status_wait`; commit comparisons in `status_at`.

use squeal_worktree::{PinnedNode, WorktreeEnv};
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use squeal_status::timing;
use squeal_status::{
    ImportsDetail, Request, TextRequest, status_json_with_daemon, status_text_with_daemon,
};

use crate::{Io, VERSION};

/// `squeal status <args>`, timed from `origin`, the binary's start.
pub fn status(args: &[String], io: &mut Io<'_>, origin: Instant) -> u8 {
    if let Some(result) = crate::status_at::owner(args, io) {
        return result;
    }
    timing::begin(origin);
    let code = untimed(args, io);
    if let Some(t) = timing::end()
        && t.total > timing::SLOW_CALL.as_secs_f64() * 1000.0
    {
        let at = squeal_zone::iso::iso_string(wall_ms()).unwrap_or_default();
        timing::write_record(&t, args, &io.cwd, code, &at, io.stderr);
    }
    code.unwrap_or(1)
}

/// The command itself; `None` where TypeScript would throw (the record's `exit` is `null`).
fn untimed(args: &[String], io: &mut Io<'_>) -> Option<u8> {
    let has = |flag: &str| args.iter().any(|a| a == flag);
    if args.iter().any(|a| a == "--at" || a.starts_with("--at=")) {
        return Some(crate::status_at::run(args, io));
    }
    let known = ["--json", "--full", "--notes"];
    if args.iter().any(|a| !known.contains(&a.as_str())) {
        return Some(crate::status_wait::run(args, io));
    }
    let all_notes = has("--notes");
    let full = all_notes || has("--full");
    let cwd = io.cwd.clone();
    let look = crate::status_wait::look::status(&io.cwd);
    let daemon = crate::status_wait::daemon(&cwd, io);
    if daemon.busy {
        let e = crate::serving::busy();
        let _ = writeln!(
            io.stderr,
            "squeal status: {e}; the results are the stored ones"
        );
    }
    let request = Request {
        cwd: &cwd,
        now: io.now,
        wall_ms: wall_ms(),
        env: io.env,
        pinned_node: &pinned_node,
        home_dir: &squeal_presence::host::home_dir,
        uid: squeal_presence::host::uid(),
        version: VERSION,
    };
    if has("--json") {
        let imports = ImportsDetail::of(full, false);
        let (mut json, available) = status_json_with_daemon(&request, imports, &daemon);
        look.tell(&mut json);
        let text = format!("{}\n", squeal_json::to_string_pretty(&json));
        let _ = io.stdout.write_all(text.as_bytes());
        return Some(look.code(u8::from(!available)));
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let t = TextRequest {
        full,
        all_notes,
        exe: &exe,
    };
    match status_text_with_daemon(&request, &t, &daemon) {
        Ok((text, available)) => {
            look.lead(io.stdout);
            let _ = io.stdout.write_all(text.as_bytes());
            Some(look.code(u8::from(!available)))
        }
        Err(error) => {
            let _ = writeln!(io.stderr, "squeal status: {}", error_text(&error));
            None
        }
    }
}

/// Capture the complete child environment only for D19. The standalone Rust CLI has no
/// session executable: look through the managers and PATH, including cwd-sensitive shims.
pub(super) fn pinned_node(root: &Path) -> std::io::Result<PinnedNode> {
    let mut vars: BTreeMap<OsString, OsString> = std::env::vars_os().collect();
    let temp = ["TMPDIR", "TMP", "TEMP"]
        .into_iter()
        .filter_map(|name| vars.get(OsStr::new(name)).map(PathBuf::from))
        .find(|path| path.is_absolute())
        .unwrap_or_else(|| PathBuf::from("/tmp"));
    let home = match vars.get(OsStr::new("HOME")) {
        Some(home) if Path::new(home).is_absolute() => PathBuf::from(home),
        _ => {
            vars.remove(OsStr::new("HOME"));
            PathBuf::from(squeal_presence::host::home_dir())
        }
    };
    // Registration requires an absolute git path; pin resolution never invokes git.
    let env = WorktreeEnv::new(root.into(), temp, home, "/usr/bin/git".into(), None, vars)?;
    Ok(env.pinned_node())
}

/// What TypeScript's uncaught throw would print first: `RangeError: Invalid time value` where
/// `toISOString` throws; a snapshot field of a type TypeScript's types exclude has no
/// TypeScript counterpart.
fn error_text(error: &squeal_status::text::FormatError) -> String {
    match error {
        squeal_status::text::FormatError::InvalidTime => {
            "RangeError: Invalid time value".to_owned()
        }
        squeal_status::text::FormatError::Decode(e) => format!("snapshot not of its type: {}", e.0),
    }
}

/// The real clock, epoch milliseconds.
pub(super) fn wall_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}
