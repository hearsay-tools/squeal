use super::decision::{Decision, Verdict};
use super::report::{no_daemon, worktree};
use super::*;
use squeal_text::{
    detail::checks::{check_parts_text, count_checks},
    words::{plural, shell_word},
};

const OTHERS: &str = "Squeal still lists the other test files; this says nothing of them.";
const NOT_LISTED: &str = "not a test file any runner here lists";

/// What an answer without proof waits for, if it names no edit (032-1264).
/// A caller cannot tell it from the files: each can have its result.
fn waits(a: &Answer, reason: Option<&str>) -> Option<(Value, String)> {
    let sel = &a.selected;
    if a.synced || reason != Some(look::REASON) || !sel.unseen.is_empty() {
        return None;
    }
    let running = n(&a.status["testFilesByPhase"]["running"]);
    let what = |what: &str| object! {"what"=>what,"running"=>running};
    let runs = match running {
        0 => String::new(),
        k => format!(" ({} running)", plural(k as f64, "test file")),
    };
    let Some(ready) = sel.ready else {
        return Some((what("comparison"), look::UNSYNCED.into()));
    };
    if !ready {
        let mut value = what("listing");
        let mut text = "the daemon has not confirmed its list of test files yet; it looks again after each edit and each run".to_owned();
        // A machine that sleeps can take longer to wake than a wait lasts.
        if let Some(remote) = a.status["remote"].as_str() {
            text = format!(
                "the daemon has not confirmed its list of test files yet; its remote: {remote}"
            );
            insert(&mut value, "remote", remote);
        }
        return Some((value, format!("{text}{runs}")));
    }
    let Some(first) = sel.unanswered.first() else {
        let text = "the daemon has not confirmed the results during this look";
        return Some((what("results"), format!("{text}{runs}")));
    };
    let more = match sel.unanswered.len() - 1 {
        0 => String::new(),
        k => format!(" and {}", plural(k as f64, "other path")),
    };
    let text = format!("the daemon has not told yet which test files read {first}{more}");
    let mut value = what("readers");
    insert(&mut value, "paths", sel.unanswered.clone());
    Some((value, text))
}

/// Why files with a result are pending.
fn confirms(sel: &Selection) -> String {
    let confirms = |f: &&selection::File| f.live == Some(phases::Phase::Confirms);
    match sel.files.iter().filter(confirms).count() {
        0 => String::new(),
        k => format!(
            "; not confirmed yet: the results of {}, as Squeal still reads what they import in this worktree",
            plural(k as f64, "test file")
        ),
    }
}

pub(super) fn named(
    a: &Answer,
    decision: Decision<'_>,
    (ms, after): (i64, &str),
    opts: &Options,
    cmd: &str,
    lint: Option<lint::Report>,
    cwd: &Path,
) -> (Value, Vec<String>) {
    let sel = &a.selected;
    let rev = n(&a.status["revision"]);
    let Decision {
        outcome,
        verdict,
        counts,
        unlisted,
        failures,
    } = decision;
    let mut lines = vec![];
    let mut files = vec![];
    let snapshot = opts.wait.is_none();
    let complete = sel.paths.iter().all(|p| p["kind"] == "test-file")
        || (a.synced && !unlisted && !sel.failed && !sel.may_lack_readers());
    let since = unseen::Since::of(&sel.unseen, a.outcome == "no-daemon");
    for (i, f) in sel.files.iter().enumerate() {
        let unseen = since
            .as_ref()
            .and_then(|at| unseen::entry(&sel.unseen, i, f, at));
        files.push(unseen.unwrap_or_else(|| details::entry(f, &a.status, cmd, cwd)));
    }
    let left = moments::describe(a, cwd, cmd, &mut files);
    let total = files.len();
    if total > 0 {
        let mut shown = sel
            .files
            .iter()
            .take(10)
            .map(|f| f.row.test_file.path.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        if total > 10 {
            shown += &format!(" and {} more", total - 10);
        }
        lines.push(format!("Selected: {shown}"));
    }
    let some = if complete { "the" } else { "at least" };
    if !complete {
        let count = if total == 0 {
            "no test file yet".into()
        } else {
            format!("at least {}", plural(total as f64, "test file"))
        };
        let why = if sel.failed {
            "a runner cannot list its test files"
        } else if a.synced && sel.may_lack_readers() {
            "Squeal still reads what the other test files import"
        } else {
            "Squeal catches up with your latest edits"
        };
        lines.push(format!(
            "Selection: {count}; the list is partial while {why}"
        ));
    }
    for p in &sel.paths {
        let path = s(&p["path"]);
        let k = n(&p["selects"]);
        if k == 0 {
            if p["kind"] == "pending-discovery" {
                lines.push(format!(
                    "Selection: the test files that read {path} are not known yet"
                ));
            }
            continue;
        }
        match s(&p["kind"]) {
            "directory" => lines.push(format!(
                "Directory: {path}; it selects {some} {} under it",
                plural(k as f64, "listed test file")
            )),
            "source" => lines.push(format!(
                "Not a listed test file: {path}; it selects {some} {} that {} it",
                plural(k as f64, "test file"),
                if k == 1 { "reads" } else { "read" }
            )),
            "not-run" => lines.push(format!(
                "Not run by Squeal: {path} is {NOT_LISTED}; it selects {some} {} that {} it, whose verdict is not its own",
                plural(k as f64, "test file"),
                if k == 1 { "reads" } else { "read" }
            )),
            _ => (),
        }
    }
    let asked = details::asked(a, cmd, cwd, &mut lines);
    if let Some(focus) = &sel.focus {
        focus::lines(focus, &mut lines);
    }
    let mut failed = vec![];
    let mut setups = vec![];
    for (failure, check) in failures {
        let c = &failure["check"];
        if c["kind"] == "setup" {
            setups.push(object!{"project"=>c["project"].clone(),"path"=>c["testPath"].clone(),"summary"=>failure["summary"].clone(),"observedAt"=>failure["observedAt"].clone()});
        }
        if !opts.json && sel.focus.is_none() {
            let when = format!(
                "observed at revision {}, {}",
                n(&failure["observedAt"]),
                if sel.unseen.is_empty() {
                    "current"
                } else {
                    "stored result"
                }
            );
            lines.push(details::failure(failure, &check, &when));
        }
        failed.push(check);
    }
    if !opts.json {
        details::told(&sel.files, &a.status, &mut lines);
    }
    let (code, result, reason) = match verdict {
        Verdict::None(why) => (3i64, "none", Some(why)),
        Verdict::Fail => (1, "fail", None),
        Verdict::Pass => (0, "pass", None),
    };
    let outcome = if snapshot { "snapshot" } else { outcome };
    let mut payload = object! {"outcome"=>outcome,"waitedMs"=>ms,"code"=>code,"result"=>result};
    if let Some(reason) = reason {
        insert(&mut payload, "reason", reason);
    }
    let (waits, awaited) = waits(a, reason).unzip();
    if let Some(waits) = waits {
        insert(&mut payload, "waitsFor", waits);
    }
    if outcome == "timeout" || a.outcome != "settled" || counts[0] != total as i64 {
        if let Some(at) = &since {
            unseen::lines(&sel.unseen, &sel.files, at, &mut lines);
        }
        let running = n(&a.status["testFilesByPhase"]["running"]);
        details::classes(&files, running, &mut lines);
        if !opts.json && sel.focus.is_none() {
            details::unsaved(&sel.files, &a.status, &mut lines);
        }
    }
    insert(&mut payload, "testFiles", files);
    insert(&mut payload, "unmatched", sel.unmatched.clone());
    insert(&mut payload, "paths", sel.paths.clone());
    insert(&mut payload, "complete", complete);
    insert(&mut payload, "leftForPause", left.files);
    if a.alone {
        insert(&mut payload, "othersListed", false);
        lines.push(OTHERS.into());
    }
    let judged = counts.iter().sum::<i64>();
    let c = count_checks(&failed);
    let mut failures = object! {"tests"=>c.tests as i64,"testFiles"=>c.test_files as i64};
    if let Some(setups) = c.setups {
        insert(&mut failures, "setups", setups as i64);
    }
    insert(
        &mut payload,
        "verdict",
        object! {"revision"=>rev,"testFiles"=>judged,"byClass"=>squeal_states::model::validity_counts(&counts),"unlisted"=>unlisted,"failures"=>failures},
    );
    if !setups.is_empty() {
        insert(&mut payload, "setups", setups);
    }
    if let Some(v) = &sel.focus {
        insert(&mut payload, "focused", v.clone());
    }
    if !asked.is_empty() {
        insert(&mut payload, "asked", asked);
    }
    if let Some(at) = &since {
        let unseen = unseen::payload(&sel.unseen, &sel.files, at);
        insert(&mut payload, "unseen", unseen);
    }
    let result = if failed.is_empty() {
        "no known failures".to_owned()
    } else {
        format!(
            "{}: {}",
            plural(failed.len() as f64, "known failure"),
            check_parts_text(c, "that did not load")
        )
    };
    let counted = format!(
        "{result}; {}, each with a current result{}",
        plural(judged as f64, "test file"),
        if snapshot {
            String::new()
        } else {
            format!(", {after}")
        }
    );
    // The worktree clause at the end of the line names the runner and its reason.
    let mut paths: Vec<_> = (sel.not_run.iter())
        .map(|p| format!("Squeal does not run {p}, which is {NOT_LISTED}"))
        .collect();
    let unmatched = sel.unexplained();
    if !unmatched.is_empty() {
        let names = unmatched.join(", ");
        paths.push(if sel.failed {
            format!("no listed test file's closure holds {names}, but a failed runner's may")
        } else {
            format!("no test file's closure holds {names}")
        });
    }
    let why = reason == Some("runner-failed") && paths.is_empty() && total > 0;
    for p in sel.partial().into_iter().filter(|_| why) {
        let (path, kind) = (s(&p["path"]), &p["kind"]);
        let part = if *kind == "directory" {
            "lie in"
        } else {
            "read"
        };
        paths.push(format!(
            "a test file of the failed runner may {part} {path}"
        ));
    }
    let paths = paths.join("; ");
    let mut line = match reason {
        None | Some("focused") if sel.focus.is_some() => {
            "Focused: selected checks only; no file verdict requested".into()
        }
        None => format!("Named test files at revision {rev}: {counted}"),
        Some("paused") => format!(
            "Named test files have no verdict: {}: {}",
            left.why, left.text
        ),
        Some("deadline") => {
            let what = if sel.focus.is_some() {
                "Focused checks"
            } else {
                "Named test files"
            };
            format!(
                "{what} have no verdict: the decision for revision {rev} finished {after}, at or past the deadline"
            )
        }
        Some("no-daemon") => {
            let at = if snapshot {
                format!(" at revision {rev}")
            } else {
                String::new()
            };
            let as_of = if snapshot {
                String::new()
            } else {
                format!("; results are as of revision {rev}")
            };
            format!(
                "Named test files have no verdict{at}: {}{as_of}; `{cmd} start` starts one",
                no_daemon(&a.status)
            )
        }
        Some("runner-failed") if !a.synced || paths.is_empty() => {
            "Named test files have no verdict: no runner here can list test files".into()
        }
        Some("unmatched" | "not-run" | "runner-failed") if total == 0 => {
            format!("No verdict: {paths}")
        }
        Some(why @ ("unmatched" | "not-run" | "runner-failed")) => {
            let which = if why == "not-run" || sel.unmatched.is_empty() {
                "selected"
            } else {
                "the other paths select"
            };
            format!(
                "Named test files have no verdict: {paths}; the test files {which} at revision {rev}: {counted}"
            )
        }
        Some("on-hold") if let Some(line) = report::merge_line(&a.status) => line,
        Some(why) => {
            let what = match why {
                "pending" => format!(
                    "{} still pending at revision {rev}{}",
                    plural(counts[1] as f64, "test file"),
                    confirms(sel)
                ),
                look::REASON => awaited.unwrap_or_else(|| look::UNSYNCED.into()),
                "unlisted" => {
                    format!("the runner has not listed the test files of revision {rev} yet")
                }
                "on-hold" => "the worktree is on hold".into(),
                _ => format!(
                    "{} without a current result at revision {rev}",
                    plural((counts[2] + counts[3]) as f64, "test file")
                ),
            };
            let deadline = if outcome == "timeout" {
                format!("the deadline passed {after}: ")
            } else {
                String::new()
            };
            format!("Named test files have no verdict: {deadline}{what}")
        }
    };
    if !paths.is_empty() && !matches!(reason, Some("unmatched" | "not-run" | "runner-failed")) {
        line += &format!("; {paths}");
    }
    if reason != Some("paused") && !left.text.is_empty() {
        line += &format!("; {}", left.text);
    }
    if let Some(at) = a.as_of {
        line += &format!(
            "; results are as of {:.1} s, the last look that finished",
            at.as_secs_f64()
        );
    }
    line += &if !sel.unseen.is_empty() {
        format!(". Selected files on record at revision {rev}: {result}")
    } else if unlisted || yes(&a.status["testFilesListed"]) {
        worktree(&a.status, &cmd.into())
    } else {
        // The decision took an empty list for a list, so its line does too.
        let mut listed = a.status.clone();
        insert(&mut listed, "testFilesListed", true);
        worktree(&listed, &cmd.into())
    };
    if matches!(
        reason,
        Some("no-daemon" | "pending" | "unlisted" | "unsynced" | "deadline")
    ) {
        let when = if reason == Some("no-daemon") {
            if snapshot {
                "once a daemon runs"
            } else {
                "again once a daemon runs"
            }
        } else {
            "again"
        };
        let mut paths = opts
            .paths
            .iter()
            .map(|p| {
                shell_word(&p.as_str().into())
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>()
            .join(" ");
        if !snapshot {
            for check in &opts.checks {
                let word = shell_word(&check.as_str().into());
                paths += &format!(" --check {}", word.to_string_lossy());
            }
        }
        line += &format!(
            ". For the verdict, wait {when}: `{cmd} status --wait {} {paths}`",
            opts.wait.map_or(60000, |d| d.as_millis())
        );
    }
    if let Some(lint) = lint {
        if !opts.json {
            lint.lines(cmd, &mut lines);
        }
        insert(&mut payload, "lint", lint.value);
    }
    lines.push(line);
    (payload, lines)
}
