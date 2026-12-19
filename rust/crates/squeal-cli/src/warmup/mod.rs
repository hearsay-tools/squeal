//! The CLI and setup share one daemon-backed warm-up. Never treat a request
//! acknowledgement, a missing listing, or a stale store as a completed run.
mod summary;
use crate::{
    Io,
    status_wait::{live::Live, warmup_text},
};
use squeal_daemon::socket::Checkpoint;
use squeal_json::Value;
use squeal_policy::{Kind, facts::PolicyFacts, load_policy};
use squeal_text::words::plural;
use std::{
    io,
    path::Path,
    time::{Duration, Instant},
};

pub(super) fn run(args: &[String], io: &mut Io<'_>) -> u8 {
    if !args.is_empty() {
        let _ = writeln!(
            io.stderr,
            "squeal warmup: takes no arguments\nusage: squeal warmup"
        );
        return 2;
    }
    let Some(root) = crate::setup::root(io, "warmup") else {
        return 1;
    };
    warm(&root, io, false)
}

pub(crate) fn setup(root: &Path, io: &mut Io<'_>) -> u8 {
    let _ = writeln!(io.stdout);
    if !root.join("node_modules").is_dir()
        && PolicyFacts::of(root, &load_policy(root)).is_ok_and(|f| {
            f.listing_runners()
                .iter()
                .any(|k| matches!(k, Kind::Vitest | Kind::Jest))
        })
    {
        let _ = writeln!(
            io.stdout,
            "squeal setup: skipped warm-up: install the repository's dependencies first, then run squeal warmup"
        );
        return 0;
    }
    warm(root, io, true)
}

fn warm(root: &Path, io: &mut Io<'_>, setup: bool) -> u8 {
    let code = match checkpoint(root, io, setup) {
        Ok(result) => result,
        Err(e) => {
            let _ = writeln!(io.stdout, "No verdict: {e}");
            3
        }
    };
    let message = match code {
        0 => {
            "every test file is current with no known failure. The results carry over to this repository's other worktrees where their inputs match."
        }
        1 => {
            "every test file has a result, with the known failures above. The results carry over to this repository's other worktrees where their inputs match."
        }
        _ => {
            "no verdict, so some test files may still lack a result; run squeal warmup again, or npx vitest run."
        }
    };
    let _ = writeln!(io.stdout, "\nsqueal warmup: {message}");
    if code != 3
        && let Err(e) = summary::print(root, io, setup)
    {
        let _ = writeln!(
            io.stderr,
            "squeal warmup: slow file summary unavailable: {e}"
        );
    }
    code
}

fn dispatch_warmup_files(live: &Live, _setup: bool, end: Instant) -> io::Result<Value> {
    // Integration: wire 032-339's forced-files request here for setup's full rerun.
    live.checkpoint(
        Checkpoint {
            wait: true,
            refresh: true,
            ..Default::default()
        },
        end,
    )
}

fn checkpoint(root: &Path, io: &mut Io<'_>, setup: bool) -> io::Result<u8> {
    let start = Instant::now();
    let (live, joined) = Live::connect(root, true, start + Duration::from_secs(30))?;
    let action = if joined { "already running" } else { "spawned" };
    writeln!(io.stdout, "Squeal daemon {action} for {}", root.display())?;
    let end = start + Duration::from_secs(600);
    let mut obs = live.status(true, end)?;
    let mut progress = start;
    let mut last = None;
    let mut asked = None;
    loop {
        if obs["held"].as_bool() == Some(true) {
            return Err(io::Error::other("the worktree is on hold"));
        }
        if ["conflict", "quiet", "unsatisfiable", "problem"]
            .iter()
            .any(|k| obs[*k].as_bool() == Some(true))
        {
            return Err(io::Error::other("the daemon cannot validate this worktree"));
        }
        if obs["ready"].as_bool() == Some(true) {
            let rev = obs["revision"].as_i64().ok_or(io::ErrorKind::InvalidData)?;
            let total = obs["fileCount"]
                .as_i64()
                .ok_or(io::ErrorKind::InvalidData)?;
            let files = plural(total as f64, "test file");
            let sample = if asked != Some(rev) {
                writeln!(
                    io.stdout,
                    "squeal warmup: checking all {files} at revision {rev}; runs every file without a current result"
                )?;
                asked = Some(rev);
                dispatch_warmup_files(&live, setup, end)?
            } else {
                live.checkpoint(Checkpoint::default(), end)?
            };
            if sample["revision"] == rev && sample["total"] == total {
                let done = total
                    - sample["unknown"]
                        .as_i64()
                        .ok_or(io::ErrorKind::InvalidData)?;
                if sample["pending"].as_bool() == Some(false) {
                    let code = match sample["result"].as_str() {
                        Some("pass") => 0,
                        Some("fail") => 1,
                        _ => 3,
                    };
                    if let Some(text) = warmup_text(io, rev, &obs["atMs"]) {
                        let confirmed = live.checkpoint(Checkpoint::default(), end)?;
                        if ["revision", "passed", "failed", "unknown", "pending"]
                            .iter()
                            .all(|k| sample[*k] == confirmed[*k])
                        {
                            writeln!(
                                io.stdout,
                                "Checkpoint completed at revision {rev}: {done} of {files} done\n\n{text}"
                            )?;
                            return Ok(code);
                        }
                    } else if progress.elapsed() > Duration::from_secs(2) {
                        return Err(io::Error::other("no matching stored test listing"));
                    }
                }
                if progress.elapsed() >= Duration::from_secs(1) && last != Some((done, total)) {
                    writeln!(io.stdout, "squeal warmup: {done} of {files} done")?;
                    last = Some((done, total));
                    progress = Instant::now();
                }
            }
        }
        if Instant::now() >= end {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_millis(100));
        obs = live.status(false, end)?;
    }
}
