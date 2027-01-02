use super::decision::Decision;
use super::*;
use squeal_text::{
    check::CheckId,
    detail::checks::{NotCurrentHeader, UNCONFIRMED_UNTOLD, failure_count_text, not_current_text},
    words::plural,
};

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
pub(super) fn worktree(status: &Value, command: &squeal_json::JsString) -> String {
    let all = list(&status["knownFailures"])
        .iter()
        .filter(|f| f["validity"] == "current")
        .filter_map(check)
        .collect::<Vec<_>>();
    let rest = NotCurrentHeader::decode(status, "status")
        .map(|h| not_current_text(&h, command).to_string_lossy().into_owned())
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

pub(super) fn decide<'a>(
    a: &'a Answer,
    opts: &Options,
    now: impl FnOnce() -> Instant,
) -> (Option<Decision<'a>>, Duration) {
    match opts.wait {
        Some(limit) if !opts.paths.is_empty() => {
            let (decision, elapsed) = Decision::wait(a, limit, now);
            (Some(decision), elapsed)
        }
        _ => (None, now().duration_since(a.start)),
    }
}
pub(super) fn print(
    a: &Answer,
    opts: &Options,
    io: &mut Io<'_>,
    (decision, elapsed): (Option<Decision<'_>>, Duration),
    lint: Option<lint::Report>,
) -> u8 {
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
        let mut payload = object! {"outcome"=>a.outcome,"waitedMs"=>ms,"transitions"=>a.edit.as_ref().map_or(0, |e| e.transitions)};
        let mut line = match a.outcome {
            "no-daemon" => format!(
                "Returned without a daemon: {}; results are as of revision {rev}",
                no_daemon(status)
            ),
            "runner-failed" => format!("Returned {after}: no runner here can list test files"),
            "on-hold" => merge_line(status)
                .unwrap_or_else(|| format!("Returned on hold at revision {rev} {after}")),
            look::REASON => format!("No verdict {after}: {}", look::UNSYNCED),
            _ => format!("Returned on timeout {after}: {}", left(status, rev)),
        };
        if let Some(edit) = &a.edit {
            insert(&mut payload, "edit", edit.payload());
            if !matches!(a.outcome, "on-hold" | look::REASON) {
                line = edit.line(status, a.outcome, &after);
            }
        }
        if a.taking && a.outcome == "timeout" {
            insert(&mut payload, "takingResults", true);
            line += "; CI's results for this worktree are still being fetched, so wait again";
        }
        line += &worktree(status, &command);
        if a.outcome == "quiet" && edit::nothing_runs(status) {
            insert(&mut payload, "nothingRunsByItself", true);
            line += ". Nothing left runs by itself; waiting again changes nothing.";
            if let Some(edit) = &a.edit {
                for name in &edit.groups {
                    line += &format!(
                        " `{command} run {name} --wait` runs the affected test files of group {name}.",
                        command = command.to_string_lossy()
                    );
                }
            }
        }
        let open = n(&status["unconfirmedImports"]);
        if open > 0 {
            insert(&mut payload, "complete", false);
            insert(&mut payload, "unconfirmedImports", open);
            if yes(&status[UNCONFIRMED_UNTOLD]) {
                insert(&mut payload, UNCONFIRMED_UNTOLD, true);
            }
        }
        insert(&mut json, "wait", payload);
        if a.outcome == look::REASON {
            insert(&mut json, "result", "none");
            insert(&mut json, "reason", look::REASON);
        }
        (
            if matches!(a.outcome, "on-hold" | "runner-failed" | look::REASON) {
                3
            } else {
                0
            },
            vec![line],
        )
    } else {
        let decision = decision.unwrap_or_else(|| Decision::classify(a));
        let (payload, lines) = super::named::named(
            a,
            decision,
            (ms, &after),
            opts,
            &command.to_string_lossy(),
            lint,
            &io.cwd,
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
        if opts.full && !a.selected.unseen.is_empty() {
            let _ = writeln!(
                io.stdout,
                "Stored at revision {rev}; see the named edits below:"
            );
        }
        if opts.full || opts.paths.is_empty() {
            let _ = writeln!(io.stdout, "{text}");
        } else {
            let _ = writeln!(io.stdout, "{}", text.lines().next().unwrap_or_default());
        }
        let _ = writeln!(io.stdout, "{}", lines.join("\n"));
    }
    code
}
