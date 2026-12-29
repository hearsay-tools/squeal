use super::decision::Decision;
use super::*;
use squeal_text::{
    check::CheckId,
    detail::checks::{NotCurrentHeader, failure_count_text, not_current_text},
    words::plural,
};
use std::collections::HashMap;

pub(super) fn merge(status: &Value) -> Option<squeal_text::work::views::Hold> {
    let hold = &status["holds"][0];
    if hold["cause"] != "merge" {
        return None;
    }
    squeal_text::work::views::Hold::decode(hold, "hold").ok()
}

pub(super) fn merge_line(status: &Value) -> Option<String> {
    use squeal_text::work::{
        holds::{merge_end_text, unmerged_paths_text},
        views::Hold,
    };
    let Hold::Merge {
        paths, path_count, ..
    } = merge(status)?
    else {
        return None;
    };
    Some(format!(
        "On hold: unresolved merge, git lists {} ({}); no verdict, since no test runs until git lists none. {}",
        plural(path_count, "unmerged path"),
        unmerged_paths_text(&paths, path_count).to_string_lossy(),
        merge_end_text(path_count)
    ))
}

pub(super) fn failures(status: &Value) -> HashMap<String, String> {
    list(&status["knownFailures"])
        .iter()
        .filter(|f| f["validity"] == "current")
        .map(|f| {
            (
                squeal_json::to_string(&f["check"]),
                s(&f["fingerprint"]).to_owned(),
            )
        })
        .collect()
}
// A changed fingerprint is one transition, not both a recovery and a break.
pub(super) fn changes(first: &HashMap<String, String>, now: &HashMap<String, String>) -> i64 {
    (first
        .iter()
        .filter(|(k, v)| now.get(*k) != Some(*v))
        .count()
        + now.keys().filter(|k| !first.contains_key(*k)).count()) as i64
}
fn write(io: &mut Io<'_>, status: &Value) {
    let _ = writeln!(io.stdout, "{}", squeal_json::to_string_pretty(status));
}
pub(super) fn unavailable(status: Value, opts: &Options, io: &mut Io<'_>) -> u8 {
    if opts.json {
        write(io, &status);
    } else {
        let _ = write!(
            io.stdout,
            "{}",
            snapshot::render(io, &status, opts, &"squeal".into())
        );
    }
    if opts.paths.is_empty() { 1 } else { 3 }
}
pub(super) fn check(f: &Value) -> Option<CheckId> {
    CheckId::decode(&f["check"], "check").ok()
}
pub(super) fn worktree(status: &Value) -> String {
    let all = list(&status["knownFailures"])
        .iter()
        .filter(|f| f["validity"] == "current")
        .filter_map(check)
        .collect::<Vec<_>>();
    let rest = NotCurrentHeader::decode(status, "status")
        .map(|h| not_current_text(&h).to_string_lossy().into_owned())
        .unwrap_or_default();
    format!(
        ". Worktree: known failures {}{rest}",
        failure_count_text(&all)
    )
}
pub(super) fn no_daemon(status: &Value) -> String {
    match status["daemon"]["since"].as_i64() {
        Some(at) => format!(
            "no daemon has validated since {}",
            squeal_text::zone::time_text(at as f64, &squeal_text::zone::Local)
        ),
        None => "no daemon is running".into(),
    }
}

/// What a pathless wait leaves at its deadline.
fn left(status: &Value, rev: i64) -> String {
    let files = n(&status["testFileCounts"]["pending"]);
    let pending = match n(&status["counts"]["pending"]) {
        // New test files have no checks yet.
        0 if files > 0 => plural(files as f64, "test file"),
        checks => plural(checks as f64, "check"),
    };
    let known = format!("{pending} pending at revision {rev}");
    let untold = "the daemon did not tell its whole queue";
    match (yes(&status[QUEUE_UNKNOWN]), files) {
        (false, _) => known,
        (true, 0) => format!("{untold} at revision {rev}, so a run may still be queued"),
        (true, _) => format!("{known}; {untold}, so more may be queued"),
    }
}

pub(super) fn print(
    a: Answer,
    opts: &Options,
    io: &mut Io<'_>,
    now: impl FnOnce() -> Instant,
) -> u8 {
    let (decision, elapsed) = match opts.wait {
        Some(limit) if !opts.paths.is_empty() => {
            let (decision, elapsed) = Decision::wait(&a, limit, now);
            (Some(decision), elapsed)
        }
        _ => (None, now().duration_since(a.start)),
    };
    let ms = elapsed.as_millis() as i64;
    let command = squeal_status::harness::status_command(
        io.env,
        &std::env::current_exe().unwrap_or_default(),
    );
    let status = &a.status;
    let mut json = status.clone();
    let rev = n(&status["revision"]);
    let after = format!("after {:.1} s", ms as f64 / 1000.);
    let (code, lines) = if opts.paths.is_empty() {
        let line = match a.outcome {
            "quiet" => match n(&status["testFilesByPhase"]["onRequest"]) {
                0 => format!("Returned on quiet: nothing pending at revision {rev} {after}"),
                waits => format!(
                    "Returned on quiet: nothing more runs by itself at revision {rev} {after}; {} {} for a request",
                    plural(waits as f64, "test file"),
                    if waits == 1 { "waits" } else { "wait" }
                ),
            },
            "news" => format!(
                "Returned on news: {} since the wait started, at revision {rev} {after}",
                plural(a.transitions as f64, "transition")
            ),
            "no-daemon" => format!(
                "Returned without a daemon: {}; results are as of revision {rev}",
                no_daemon(status)
            ),
            "runner-failed" => format!("Returned {after}: no runner here can list test files"),
            "on-hold" => merge_line(status)
                .unwrap_or_else(|| format!("Returned on hold at revision {rev} {after}")),
            _ => format!("Returned on timeout {after}: {}", left(status, rev)),
        };
        insert(
            &mut json,
            "wait",
            object! {"outcome"=>a.outcome,"waitedMs"=>ms,"transitions"=>a.transitions},
        );
        (
            if matches!(a.outcome, "on-hold" | "runner-failed") {
                3
            } else {
                0
            },
            vec![line + &worktree(status)],
        )
    } else {
        let decision = decision.unwrap_or_else(|| Decision::classify(&a));
        let (payload, lines) = super::named::named(
            &a,
            decision,
            ms,
            opts,
            &command.to_string_lossy(),
            rev,
            &after,
        );
        let code = n(&payload["code"]) as u8;
        insert(
            &mut json,
            if opts.wait.is_some() { "wait" } else { "named" },
            payload.clone(),
        );
        insert(&mut json, "selection", payload);
        (code, lines)
    };
    if opts.json {
        write(io, &json);
        let _ = writeln!(io.stderr, "{}", lines.join("\n"));
    } else {
        let text = snapshot::render(io, status, opts, &command);
        if opts.full || opts.paths.is_empty() {
            let _ = writeln!(io.stdout, "{text}");
        } else {
            let _ = writeln!(io.stdout, "{}", text.lines().next().unwrap_or_default());
        }
        let _ = writeln!(io.stdout, "{}", lines.join("\n"));
    }
    code
}
