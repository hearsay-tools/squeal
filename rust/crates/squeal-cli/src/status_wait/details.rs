//! Selection details shared by the snapshot and wait renderers.
use super::*;
use squeal_text::{
    check::{CheckId, format_check},
    retry::unsaved_text,
    words::plural,
};

pub(super) fn asked(a: &Answer, cmd: &str, cwd: &Path, lines: &mut Vec<String>) -> Vec<Value> {
    let mut entries = vec![];
    for ask in &a.asked {
        let state = ask.state;
        let pending = ask.outcome.is_none();
        let mut entry = ask.file.json();
        insert(&mut entry, "pending", pending);
        if let Some(outcome) = &ask.outcome {
            insert(&mut entry, "outcome", outcome.as_str());
        }
        let path = &ask.file.path;
        let arg = crate::code::path_word(cwd, Path::new(s(&a.status["worktreeRoot"])), path);
        let tail = if pending { "; the run is pending" } else { "" };
        lines.push(format!("Run asked: {path} was {state} with nothing queued, so this wait asked its one run at these inputs, as `{cmd} retry {arg}` does{tail}."));
        entries.push(entry);
    }
    entries
}
/// Of a file that has a result, and is pending all the same (032-1425).
const CONFIRMS: &str =
    "it has a result, and Squeal still reads what the file imports in this worktree";
const NOT_RUN: &str = r#"not run here (whenLost "not-run")"#;
const STALE: &str = "its saved result is of other inputs, and what changed since then was not kept";

fn unknown<'a>(f: &selection::File, status: &'a Value) -> Option<&'a Value> {
    let all = list(&status["unknownTestFiles"]["files"]);
    all.iter().find(|v| v["testFile"] == f.row.test_file.json())
}

/// Of a known failure that no result proves (032-1333).
fn not_saved(f: &selection::File, status: &Value) -> String {
    const LEAD: &str = "no result of it is saved";
    let mut text = match unknown(f, status).and_then(|v| v["reason"].as_str()) {
        Some(why) if why.starts_with(LEAD) => why.into(),
        Some(why) => format!("{LEAD}: {why}"),
        None => LEAD.into(),
    };
    if f.live == Some(phases::Phase::Running) {
        text += "; it runs again now";
    }
    text
}

/// One line for each file whose failure `named` lists and that keeps no result.
pub(super) fn told(files: &[selection::File], status: &Value, lines: &mut Vec<String>) {
    for f in files.iter().filter(|f| f.told) {
        let why = not_saved(f, status);
        lines.push(format!("  {}: {why}", label(&f.row.test_file.json())));
    }
}

pub(super) fn entry(f: &selection::File, status: &Value, cmd: &str, cwd: &Path) -> Value {
    let mut entry = f.row.test_file.json();
    insert(&mut entry, "state", f.state.as_str());
    if let Some(word) = f.verdict {
        insert(&mut entry, "verdict", word);
    }
    let path = &f.row.test_file.path;
    if f.told
        && let Some((_, at)) = f.seen
    {
        let last = object! {"result"=>"failed","revision"=>at,"saved"=>false};
        insert(&mut entry, "lastRun", last);
        insert(&mut entry, "reason", not_saved(f, status));
    } else if f.state == Validity::Pending
        && let Some(hold) = report::merge(status)
    {
        let reason = squeal_text::work::holds::on_hold_text(&hold);
        insert(
            &mut entry,
            "reason",
            format!("queued, {}", reason.to_string_lossy()),
        );
        insert(&mut entry, "next", "none of Squeal's commands advances it");
    } else if matches!(f.state, Validity::Unknown | Validity::Stale) {
        let unknown = unknown(f, status);
        let reason = unknown
            .and_then(|v| v["reason"].as_str())
            .or(f.why.as_deref())
            .unwrap_or("no reason was kept");
        // The last try can have met something else than the last run did.
        let last_try = f.away.as_ref().filter(|_| reason.contains(NOT_RUN));
        let last_try = last_try.map(|a| format!("{}; {NOT_RUN}", a.text));
        let reason = last_try.as_deref().unwrap_or(reason);
        let lead = if unknown.is_some_and(|v| yes(&v["ran"])) {
            "ran, nothing recorded"
        } else {
            "no result"
        };
        let mut reason = match (unknown, f.state) {
            // A result is there, only not of the files as they are now.
            (None, Validity::Stale) => match (&f.why, f.seen) {
                (Some(why), _) => why.clone(),
                (None, Some(_)) => "no saved result is of the files as they are now".into(),
                (None, None) => STALE.into(),
            },
            _ => format!("{lead}: {reason}"),
        };
        if let Some((outcome, at)) = f.seen {
            let word = if outcome == Outcome::Fail {
                "failed"
            } else {
                "passed"
            };
            let not_saved = match &f.away {
                Some(away) => {
                    let why = match away.lost {
                        true => "the machine that runs it was not reached",
                        false => &away.text,
                    };
                    format!(" here and was not saved, as {why}")
                }
                None => ", which is not a saved result".into(),
            };
            reason += &format!("; its last run, at revision {at}, {word}{not_saved}");
            insert(
                &mut entry,
                "lastRun",
                object! {"result"=>word,"revision"=>at,"saved"=>false},
            );
        }
        insert(&mut entry, "reason", reason);
        if f.row.key.is_some() {
            let arg = crate::code::path_word(cwd, Path::new(s(&status["worktreeRoot"])), path);
            let action = format!("{cmd} retry {arg}");
            insert(&mut entry, "next", format!("`{action}` runs it once"));
            insert(&mut entry, "command", action);
        }
    } else if f.state == Validity::Pending {
        insert(
            &mut entry,
            "reason",
            match f.live {
                Some(phases::Phase::Queued) => "queued",
                Some(phases::Phase::Running) => "running",
                Some(phases::Phase::Confirms) => CONFIRMS,
                Some(phases::Phase::Folder(_)) => "waits for a folder that it lists",
                _ => f.row.pending.map_or("pending", |p| p.as_str()),
            },
        );
    }
    entry
}

/// A failure: the check, what it said, and where and when it was seen.
pub(super) fn failure(failure: &Value, check: &CheckId, when: &str) -> String {
    let loc = &failure["location"];
    let at = if loc.is_null() {
        String::new()
    } else {
        let [line, column] = [n(&loc["line"]), n(&loc["column"])];
        format!("at {}:{line}:{column}, ", s(&loc["path"]))
    };
    format!(
        "  FAIL  {}\n        {}\n        {at}{when}",
        format_check(check).to_string_lossy(),
        s(&failure["summary"])
    )
}

/// What the last run of the selected files saw and did not save (032-875).
/// It is no verdict of the files as they are now.
pub(super) fn unsaved(files: &[selection::File], status: &Value, lines: &mut Vec<String>) {
    for f in files.iter().filter(|f| f.seen.is_some()) {
        if matches!(f.state, Validity::Pending | Validity::Current) {
            continue;
        }
        let file = &f.row.test_file;
        for known in list(&status["knownFailures"]) {
            let c = &known["check"];
            if yes(&known["unsaved"])
                && c["project"] == file.project.as_str()
                && c["testPath"] == file.path.as_str()
                && let Some(check) = report::check(known)
            {
                let when = unsaved_text(n(&known["observedAt"]) as f64);
                lines.push(failure(known, &check, &when));
            }
        }
    }
}

/// Pending files that wait alike share a line, as in stable (032-688).
/// `running`: how many test files of the worktree run now.
fn waits(group: &[&Value], running: i64, lines: &mut Vec<String>) {
    let held = group
        .iter()
        .find(|f| s(&f["reason"]).starts_with("queued, on hold"));
    let mut reasons = vec!["running", "queued", "pending"];
    for f in group {
        let reason = s(&f["reason"]);
        if !reasons.contains(&reason) {
            reasons.push(reason);
        }
    }
    for reason in reasons {
        let alike = group.iter().filter(|f| f["reason"] == reason);
        let paths: Vec<_> = alike.map(|f| label(f)).collect();
        let count = paths.len();
        if count == 0 {
            continue;
        }
        let mut line = format!("  {count} {reason}");
        if reason == "queued" && running > 0 {
            line += &format!(" behind {running} running");
        }
        line += &format!(": {}", paths[..count.min(10)].join(", "));
        if count > 10 {
            line += &format!(" and {} more", count - 10);
        }
        if let Some(f) = held.filter(|f| f["reason"] == reason) {
            line += &format!("; {}", s(&f["next"]));
        }
        lines.push(line);
    }
}

pub(super) fn label(f: &Value) -> String {
    let path = s(&f["path"]);
    match s(&f["project"]) {
        "" => path.into(),
        project => format!("{project}: {path}"),
    }
}

pub(super) fn classes(files: &[Value], running: i64, lines: &mut Vec<String>) {
    for class in ["pending", "current", "stale", "unknown"] {
        let group = files
            .iter()
            .filter(|f| f["state"] == class)
            .collect::<Vec<_>>();
        if group.is_empty() {
            continue;
        }
        lines.push(format!(
            "{}{} ({}):",
            class[..1].to_uppercase(),
            &class[1..],
            group.len()
        ));
        if class == "pending" {
            waits(&group, running, lines);
            continue;
        }
        let mut told: Vec<(&str, String)> = vec![];
        for f in group {
            let verdict = f["verdict"].as_str();
            let word = verdict.unwrap_or_else(|| s(&f["reason"]));
            // Many files are stale for one change: it is named once. A cause that
            // leaves names out can be another one.
            let cause = verdict.and_then(|_| stale::cause(s(&f["reason"])));
            let since = cause.map_or(String::new(), |cause| {
                let same = told.iter().find(|(c, _)| *c == cause);
                if let Some((_, first)) = same.filter(|_| !cause.ends_with(" more")) {
                    return format!("; same change as {first}");
                }
                told.push((cause, label(f)));
                format!("; changed since then: {cause}")
            });
            let next = f["next"]
                .as_str()
                .map(|n| format!("; {n}"))
                .unwrap_or_default();
            lines.push(format!("  {}: {}{since}{next}", plural(1., word), label(f)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::object;

    #[test]
    fn pending_files_share_a_line_with_why_they_wait() {
        let file = |i: i64, reason: &str| object! {"project"=>"","path"=>format!("t{i:02}"),"state"=>"pending","reason"=>reason};
        let mut files: Vec<_> = (0..12).map(|i| file(i, "queued")).collect();
        files.push(file(12, "running"));
        let mut lines = vec![];
        classes(&files, 4, &mut lines);
        let queued = "t00, t01, t02, t03, t04, t05, t06, t07, t08, t09 and 2 more";
        let want = [
            "Pending (13):".into(),
            "  1 running: t12".into(),
            format!("  12 queued behind 4 running: {queued}"),
        ];
        assert_eq!(lines, want);
        lines.clear();
        classes(&files[..1], 0, &mut lines);
        assert_eq!(lines, ["Pending (1):", "  1 queued: t00"]);
    }

    /// 032-1266
    #[test]
    fn stale_files_say_on_their_line_what_changed_and_the_same_once() {
        let file = |path: &str, why: &str| object! {"project"=>"","path"=>path,"state"=>"stale","verdict"=>"pass","reason"=>format!("its saved result is from revision 2{why}"),"next"=>"`x`"};
        let files = [
            file(
                "a",
                "; changed since then: b.mjs, c.mjs; its last run, at revision 3, passed",
            ),
            file("b", "; changed since then: b.mjs, c.mjs"),
            file("c", ", and what changed since then was not kept"),
            file("d", "; changed since then: b.mjs"),
            file("e", "; changed since then: b.mjs, c.mjs"),
            file("f", "; changed since then: b.mjs, c.mjs, d.mjs, 2 more"),
            file("g", "; changed since then: b.mjs, c.mjs, d.mjs, 2 more"),
        ];
        let mut lines = vec![];
        classes(&files, 0, &mut lines);
        let want = [
            "Stale (7):",
            "  1 pass: a; changed since then: b.mjs, c.mjs; `x`",
            "  1 pass: b; same change as a; `x`",
            "  1 pass: c; `x`",
            "  1 pass: d; changed since then: b.mjs; `x`",
            "  1 pass: e; same change as a; `x`",
            "  1 pass: f; changed since then: b.mjs, c.mjs, d.mjs, 2 more; `x`",
            "  1 pass: g; changed since then: b.mjs, c.mjs, d.mjs, 2 more; `x`",
        ];
        assert_eq!(lines, want);
    }
}
