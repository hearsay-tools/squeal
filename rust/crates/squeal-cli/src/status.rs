//! Pathless `squeal status [--full] [--notes] [--json]` (spec 032 D10; rows 032-08, 032-22), as
//! `status` in `src/cli/main.ts` answers it: `--json` prints `statusSnapshotJson(readStatus(...))`;
//! the text form leads with the no-daemon notice, then `formatStatus`, then the harness line.
//! Exit 0 when the store answered and 1 when it did not. `timedStatus` wraps both: a call slower
//! than 5 s leaves its timing record (`squeal_status::timing`).
//!
//! Not in this build: paths, `--wait`, `--at`, `--check` and `--help`; each exits 2.

use std::time::{Instant, SystemTime, UNIX_EPOCH};

use squeal_status::timing;
use squeal_status::{ImportsDetail, Request, TextRequest, status_json, status_text};

use crate::{Io, VERSION};

/// `squeal status <args>`, timed from `origin`, the binary's start.
pub fn status(args: &[String], io: &mut Io<'_>, origin: Instant) -> u8 {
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
    let known = ["--json", "--full", "--notes"];
    if let Some(other) = args.iter().find(|a| !known.contains(&a.as_str())) {
        let _ = writeln!(
            io.stderr,
            "squeal status {other}: not in this build; it answers pathless status [--full] [--notes] [--json] (spec 032 D10)"
        );
        return Some(2);
    }
    let all_notes = has("--notes");
    let full = all_notes || has("--full");
    let cwd = io.cwd.clone();
    let request = Request {
        cwd: &cwd,
        now: io.now,
        wall_ms: wall_ms(),
        env: io.env,
        home_dir: &squeal_presence::host::home_dir,
        uid: squeal_presence::host::uid(),
        version: VERSION,
    };
    if has("--json") {
        let imports = if full {
            ImportsDetail::All
        } else {
            ImportsDetail::Newest
        };
        let (json, available) = status_json(&request, imports);
        let text = format!("{}\n", squeal_json::to_string_pretty(&json));
        let _ = io.stdout.write_all(text.as_bytes());
        return Some(if available { 0 } else { 1 });
    }
    let exe = std::env::current_exe().unwrap_or_default();
    let t = TextRequest {
        full,
        all_notes,
        exe: &exe,
    };
    match status_text(&request, &t) {
        Ok((text, available)) => {
            let _ = io.stdout.write_all(text.as_bytes());
            Some(if available { 0 } else { 1 })
        }
        Err(error) => {
            let _ = writeln!(io.stderr, "squeal status: {}", error_text(&error));
            None
        }
    }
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
fn wall_ms() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64)
}
