//! The CLI and setup share one daemon-backed warm-up. Never treat a request
//! acknowledgement, a missing listing, or a stale store as a completed run.
mod summary;
use crate::{
    Io, failed_runner, serving,
    status_wait::{live::Live, warmup_text},
};
use squeal_daemon::socket::Checkpoint;
use squeal_json::Value;
use squeal_policy::{Kind, LoadedPolicy, facts::PolicyFacts, load_policy};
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

/// Warm-up covers Jest too, which the policy's listing runners omit.
fn runners(root: &Path) -> Vec<Kind> {
    let loaded = load_policy(root);
    let Ok(facts) = PolicyFacts::of(root, &loaded) else {
        return Vec::new();
    };
    let mut kinds = facts.listing_runners().to_vec();
    if !jest_projects(&loaded).is_empty() {
        kinds.push(Kind::Jest);
    }
    kinds
}

fn jest_projects(loaded: &LoadedPolicy) -> &[Value] {
    loaded
        .policy
        .get(Kind::Jest.key())
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

/// Like setup's Jest probe, start at the project's cwd, not the worktree root.
fn finds_jest(root: &Path, project: &Value) -> bool {
    let cwd = project["cwd"].as_str().unwrap_or_else(|| {
        let config = project["config"].as_str().unwrap_or_default();
        config.rsplit_once('/').map_or("", |(dir, _)| dir)
    });
    root.join(squeal_text::posix::normalize(cwd))
        .ancestors()
        .take_while(|dir| dir.starts_with(root))
        .any(|dir| dir.join("node_modules/jest/package.json").is_file())
}

fn needs_install(root: &Path) -> bool {
    if root.join("node_modules").is_dir() {
        return false;
    }
    let loaded = load_policy(root);
    let Ok(facts) = PolicyFacts::of(root, &loaded) else {
        return false;
    };
    let jest = jest_projects(&loaded);
    facts.listing_runners().contains(&Kind::Vitest)
        || (!jest.is_empty() && !jest.iter().any(|project| finds_jest(root, project)))
}

pub(crate) fn setup(root: &Path, io: &mut Io<'_>) -> u8 {
    let _ = writeln!(io.stdout);
    if needs_install(root) {
        let _ = writeln!(
            io.stdout,
            "squeal setup: skipped warm-up: install the repository's dependencies first, then run squeal warmup"
        );
        return 0;
    }
    warm(root, io, true)
}

/// What the final line says: a code, and why the checkpoint is not complete.
struct End {
    checkpoint: Option<String>,
    code: u8,
    failed: Option<String>,
    /// Test files of which no result can be saved, with all others done.
    unsaved: i64,
}

const CARRIES: &str =
    "The results carry over to this repository's other worktrees where their inputs match.";

fn message(root: &Path, end: &End) -> String {
    if end.unsaved > 0 && end.failed.is_none() {
        let files = plural(end.unsaved as f64, "test file");
        let rest = if end.code == 1 {
            "every other test file has a result, with the known failures above"
        } else {
            "every other test file is current with no known failure"
        };
        return format!(
            "{rest}. No result of {files} can be saved; squeal status <test file> says why. {CARRIES}"
        );
    }
    match (end.code, &end.failed) {
        (0, _) => format!("every test file is current with no known failure. {CARRIES}"),
        (1, None) => {
            format!("every test file has a result, with the known failures above. {CARRIES}")
        }
        (1, Some(why)) => format!(
            "not complete: {why}. The other runners have the known failures above. {CARRIES}"
        ),
        (_, Some(why)) => {
            format!("not complete: {why}. Repair it, then run squeal warmup again.")
        }
        (_, None) => {
            let hand = failed_runner::by_hand(&runners(root))
                .map_or_else(String::new, |commands| format!(", or {commands}"));
            format!(
                "no verdict, so some test files may still lack a result; run squeal warmup again{hand}."
            )
        }
    }
}

fn warm(root: &Path, io: &mut Io<'_>, setup: bool) -> u8 {
    let end = checkpoint(root, io).unwrap_or_else(|e| {
        let _ = writeln!(io.stdout, "No verdict: {e}");
        End {
            checkpoint: None,
            code: 3,
            failed: failed_runner::stored(root),
            unsaved: 0,
        }
    });
    let _ = writeln!(io.stdout, "\nsqueal warmup: {}", message(root, &end));
    if (end.code != 3 || end.unsaved > 0)
        && let Err(e) = summary::print(root, io, setup, end.checkpoint.as_deref())
    {
        let _ = writeln!(
            io.stderr,
            "squeal warmup: slow file summary unavailable: {e}"
        );
    }
    // The set-up is complete, and a new run of it changes nothing here.
    if setup && end.unsaved > 0 && end.failed.is_none() && end.code == 3 {
        return 0;
    }
    end.code
}

fn checkpoint(root: &Path, io: &mut Io<'_>) -> io::Result<End> {
    let start = Instant::now();
    let by = start + Duration::from_secs(30);
    let end = start + Duration::from_secs(600);
    let mut told = false;
    let (live, mut obs) = serving::opened(root, by, || {
        let (live, joined) = Live::connect(root, true, by)?;
        // The registration does not prove that its owner still runs. A busy one has only
        // not listed yet.
        match live.status(false, by) {
            Err(e) if e.kind() != io::ErrorKind::WouldBlock => return Err(e),
            _ => (),
        }
        if !std::mem::replace(&mut told, true) {
            let action = if joined { "already running" } else { "spawned" };
            writeln!(io.stdout, "Squeal daemon {action} for {}", root.display())?;
        }
        live.wake_warmup(end)?;
        let refresh = || live.status(true, end);
        let obs = failed_runner::listed(end, |o| o, refresh, || live.status(false, end))?;
        Ok((live, obs))
    })?;
    let mut progress = start;
    let mut last = None;
    let mut matching = None;
    let mut asked: Option<String> = None;
    loop {
        if obs["held"].as_bool() == Some(true) {
            return Err(io::Error::other("the worktree is on hold"));
        }
        if failed_runner::alone(&obs) {
            return Ok(End {
                checkpoint: None,
                code: 3,
                failed: failed_runner::why(root, &obs),
                unsaved: 0,
            });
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
            if total == 0 {
                return Err(io::Error::other("the daemon listed no test files"));
            }
            let files = plural(total as f64, "test file");
            if asked.is_none() {
                match live.warmup(rev, end) {
                    Ok(id) => {
                        writeln!(
                            io.stdout,
                            "squeal warmup: runs all {files}, current ones too, to record the ignored paths each reads"
                        )?;
                        asked = Some(id);
                    }
                    Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                    // A concurrent edit can move the revision before admission.
                    // Do not wait ten minutes on a daemon that lacks this operation.
                    Err(e) if e.kind() == io::ErrorKind::InvalidInput && Instant::now() < by => {}
                    Err(e) => return Err(e),
                }
            }
            if let Some(id) = &asked
                && let Some((at, complete)) = live.warmup_end(id)?
            {
                if at != rev && complete {
                    return Err(io::Error::other("the worktree changed after the warm-up"));
                }
                let sample = live.checkpoint(Checkpoint::default(), end)?;
                if sample["revision"] != rev || sample["total"] != total {
                    return Err(io::Error::other("the inventory changed after the warm-up"));
                }
                let unknown = sample["unknown"]
                    .as_i64()
                    .ok_or(io::ErrorKind::InvalidData)?;
                let done = total - unknown;
                // Another version of the daemon does not count them.
                let unsaved = sample["unsaved"]
                    .as_i64()
                    .filter(|n| *n > 0 && *n == unknown);
                if !complete && unsaved.is_none() && failed_runner::why(root, &obs).is_none() {
                    return Err(io::Error::other("the warm-up checkpoint was abandoned"));
                }
                if sample["pending"].as_bool() == Some(false) {
                    let code = match sample["result"].as_str() {
                        Some("pass") => 0,
                        Some("fail") => 1,
                        _ if unsaved.is_some() && sample["failed"].as_i64() > Some(0) => 1,
                        _ => 3,
                    };
                    let told = live.report(end)?;
                    if crate::status_wait::same_cut(&sample, &told)
                        && let Some(text) = warmup_text(io, &told)
                    {
                        let confirmed = live.checkpoint(Checkpoint::default(), end)?;
                        if crate::status_wait::same_cut(&sample, &confirmed) {
                            let failed = failed_runner::why(root, &live.status(false, end)?);
                            let (ended, code) = match (&failed, code) {
                                (Some(_), 0) => ("is not complete", 3),
                                (Some(_), _) => ("is not complete", code),
                                (None, _) => ("completed", code),
                            };
                            writeln!(
                                io.stdout,
                                "Checkpoint {ended} at revision {rev}: {done} of {files} done\n\n{text}"
                            )?;
                            return Ok(End {
                                checkpoint: Some(id.clone()),
                                code,
                                failed,
                                unsaved: unsaved.unwrap_or(0),
                            });
                        }
                    } else if matching.get_or_insert_with(Instant::now).elapsed()
                        > Duration::from_secs(2)
                    {
                        return Err(io::Error::other("no matching stored test listing"));
                    }
                }
            } else if let Some(id) = &asked
                && progress.elapsed() >= Duration::from_secs(1)
            {
                progress = Instant::now();
                let done = live.warmup_done(id)?;
                if last != Some((done, total)) {
                    writeln!(io.stdout, "squeal warmup: {done} of {files} done")?;
                    last = Some((done, total));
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
