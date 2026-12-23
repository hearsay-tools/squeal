use super::report::{check, no_daemon, worktree};
use super::*;
use squeal_text::{
    check::format_check,
    detail::checks::{check_parts_text, count_checks},
    words::{plural, shell_word},
};

pub(super) fn named(
    a: &Answer,
    opts: &Options,
    cmd: &str,
    rev: i64,
    after: &str,
) -> (Value, Vec<String>) {
    let sel = &a.selected;
    let mut counts = [0; 4];
    let mut lines = vec![];
    let mut files = vec![];
    let snapshot = opts.wait.is_none();
    let unlisted = yes(&a.status["runnerPartPending"])
        || !yes(&a.status["testFilesListed"])
        || yes(&a.status["awaitingInstall"]);
    let complete = sel.paths.iter().all(|p| p["kind"] == "test-file")
        || (a.synced && !unlisted && !sel.failed);
    for f in &sel.files {
        counts[f.state.index()] += 1;
        files.push(details::entry(f, &a.status, cmd));
    }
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
            _ => (),
        }
    }
    let asked = details::asked(a, cmd, &mut lines);
    let focused = sel.focus.as_ref().map(|v| focus::lines(v, &mut lines));
    let mut failed = vec![];
    let mut setups = vec![];
    for failure in list(&a.status["knownFailures"]) {
        let c = &failure["check"];
        if failure["validity"] != "current"
            || !sel.files.iter().any(|f| {
                c["project"] == f.row.test_file.project.as_str()
                    && (c["kind"] == "setup" || c["testPath"] == f.row.test_file.path.as_str())
            })
        {
            continue;
        }
        if let Some(check) = check(failure) {
            if c["kind"] == "setup" {
                setups.push(object!{"project"=>c["project"].clone(),"path"=>c["testPath"].clone(),"summary"=>failure["summary"].clone(),"observedAt"=>failure["observedAt"].clone()});
            }
            if !opts.json && focused.is_none() {
                lines.push(format!(
                    "  FAIL  {}\n        {}",
                    format_check(&check).to_string_lossy(),
                    s(&failure["summary"])
                ));
                let loc = &failure["location"];
                let at = if loc.is_null() {
                    String::new()
                } else {
                    format!(
                        "at {}:{}:{}, ",
                        s(&loc["path"]),
                        n(&loc["line"]),
                        n(&loc["column"])
                    )
                };
                lines.push(format!(
                    "        {at}observed at revision {}, current",
                    n(&failure["observedAt"])
                ));
            }
            failed.push(check);
        }
    }
    let reason = match a.outcome {
        "no-daemon" | "on-hold" | "runner-failed" => Some(a.outcome),
        _ if !a.synced => Some("unsynced"),
        _ if unlisted => Some("unlisted"),
        _ if total == 0 => Some("unmatched"),
        _ if counts[1] > 0 => Some("pending"),
        _ if counts[2] + counts[3] > 0 => Some("not-current"),
        _ if focused == Some(0) => Some("focused"),
        _ if failed.is_empty() && sel.files.iter().any(|f| f.verdict == Some("fail")) => {
            Some("unsynced")
        }
        _ if failed.is_empty() && !sel.unmatched.is_empty() => Some("unmatched"),
        _ => None,
    };
    let reason = match reason {
        Some("unmatched") if sel.failed => Some("runner-failed"),
        reason => reason,
    };
    let (code, result) = if reason.is_some() {
        (3i64, "none")
    } else if focused.is_some() || !failed.is_empty() {
        (1, "fail")
    } else {
        (0, "pass")
    };
    let outcome = if snapshot {
        "snapshot"
    } else if focused.is_some() && a.outcome == "settled" {
        "focused"
    } else {
        a.outcome
    };
    let mut payload = object! {"outcome"=>outcome,"waitedMs"=>a.ms,"code"=>code,"result"=>result};
    if let Some(reason) = reason {
        insert(&mut payload, "reason", reason);
    }
    if a.outcome != "settled" || counts[0] != total as i64 {
        details::classes(&files, &mut lines);
    }
    insert(&mut payload, "testFiles", files);
    insert(&mut payload, "unmatched", sel.unmatched.clone());
    insert(&mut payload, "paths", sel.paths.clone());
    insert(&mut payload, "complete", complete);
    insert(&mut payload, "leftForPause", Value::Array(vec![]));
    let c = count_checks(&failed);
    let mut failures = object! {"tests"=>c.tests as i64,"testFiles"=>c.test_files as i64};
    if let Some(setups) = c.setups {
        insert(&mut failures, "setups", setups as i64);
    }
    insert(
        &mut payload,
        "verdict",
        object! {"revision"=>rev,"testFiles"=>total as i64,"byClass"=>squeal_states::model::validity_counts(&counts),"unlisted"=>unlisted,"failures"=>failures},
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
        plural(total as f64, "test file"),
        if snapshot {
            String::new()
        } else {
            format!(", {after}")
        }
    );
    // The worktree clause at the end of the line names the runner and its reason.
    let paths = if sel.failed {
        format!(
            "no listed test file's closure holds {}, but a failed runner's may",
            sel.unmatched.join(", ")
        )
    } else {
        format!("no test file's closure holds {}", sel.unmatched.join(", "))
    };
    let mut line = match reason {
        None | Some("focused") if focused.is_some() => {
            "Focused: selected checks only; no file verdict requested".into()
        }
        None => format!("Named test files at revision {rev}: {counted}"),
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
        Some("runner-failed") if !a.synced || sel.unmatched.is_empty() => {
            "Named test files have no verdict: no runner here can list test files".into()
        }
        Some("unmatched" | "runner-failed") if total == 0 => format!("No verdict: {paths}"),
        Some("unmatched" | "runner-failed") => format!(
            "Named test files have no verdict: {paths}; the test files the other paths select at revision {rev}: {counted}"
        ),
        Some(why) => {
            let what = match why {
                "pending" => format!(
                    "{} still pending at revision {rev}",
                    plural(counts[1] as f64, "test file")
                ),
                "unsynced" => "the daemon has not stored its pass over the latest edits".into(),
                "unlisted" => {
                    format!("the runner has not listed the test files of revision {rev} yet")
                }
                "on-hold" => "the worktree is on hold".into(),
                _ => format!(
                    "{} without a current result at revision {rev}",
                    plural((counts[2] + counts[3]) as f64, "test file")
                ),
            };
            let deadline = if !snapshot && a.outcome == "timeout" {
                format!("the deadline passed {after}: ")
            } else {
                String::new()
            };
            format!("Named test files have no verdict: {deadline}{what}")
        }
    };
    if !sel.unmatched.is_empty() && !matches!(reason, Some("unmatched" | "runner-failed")) {
        line += &format!("; {paths}");
    }
    line += &worktree(&a.status);
    if matches!(
        reason,
        Some("no-daemon" | "pending" | "unlisted" | "unsynced")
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
        let paths = opts
            .paths
            .iter()
            .map(|p| {
                shell_word(&p.as_str().into())
                    .to_string_lossy()
                    .into_owned()
            })
            .collect::<Vec<_>>()
            .join(" ");
        line += &format!(
            ". For the verdict, wait {when}: `{cmd} status --wait {} {paths}`",
            opts.wait.map_or(60000, |d| d.as_millis())
        );
    }
    lines.push(line);
    (payload, lines)
}
