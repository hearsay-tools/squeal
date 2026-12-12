//! `squeal status --json` without paths (spec 032 D10, Slice 1b), as `status` in
//! `src/cli/main.ts` answers it: `statusSnapshotJson(readStatus(cwd, ...))`, exit 0 when the store
//! answered and 1 when it did not.
//!
//! Not in this build: text `status` (the formatter and its `git status` comparison), paths,
//! `--wait`, `--at`, `--full`, `--notes`, `--check` and `--help`; each exits 2.

use std::time::{SystemTime, UNIX_EPOCH};

use squeal_status::{Request, status_json};

use crate::{Io, VERSION};

/// `squeal status <args>`.
pub fn status(args: &[String], io: &mut Io<'_>) -> u8 {
    if args.len() != 1 || args[0] != "--json" {
        let _ = writeln!(
            io.stderr,
            "squeal status: only pathless status --json is in this build (spec 032 D10, Slice 1b)"
        );
        return 2;
    }
    let wall_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_millis() as f64);
    let cwd = io.cwd.clone();
    let request = Request {
        cwd: &cwd,
        now: io.now,
        wall_ms,
        env: io.env,
        version: VERSION,
    };
    let (json, available) = status_json(&request);
    let text = format!("{}\n", squeal_json::to_string_pretty(&json));
    let _ = io.stdout.write_all(text.as_bytes());
    if available { 0 } else { 1 }
}
