//! The Hold owns group order and the decision. Subjects come from the same observation.
use super::*;
use crate::stop_facts::{LintFile, Recorded, RecordedClass};
use squeal_text::work::feed_late::runners_have;
use std::collections::HashMap;
use stop::Cause;

fn path(id: &J) -> Result<J> {
    let nul = id.units().position(|u| u == 0).ok_or(Error::InvalidQuery)?;
    Ok(id.slice(nul + 1, id.len_utf16()))
}
fn subject(f: &LintFile) -> J {
    if f.tool == "eslint" {
        f.path.as_str().into()
    } else {
        js![f.path, " (", f.tool, ")"]
    }
}

pub(super) fn predecessors(before: &[(&str, u64)]) -> J {
    if before.is_empty() {
        return J::new();
    }
    let names: Vec<_> = before.iter().map(|(name, _)| J::from(*name)).collect();
    let counts: Vec<_> = before.iter().map(|(_, n)| J::from(n.to_string())).collect();
    js![
        " They have not started: they run after the ",
        and(&names),
        if names.len() == 1 {
            " group, which has "
        } else {
            " groups, which have "
        },
        and(&counts),
        if matches!(before, [(_, 1)]) {
            " test file pending."
        } else {
            " test files pending."
        }
    ]
}

fn unlisted(s: &Status, group: &str, start: bool) -> J {
    js![
        runners_have(s.header.runners.as_deref(), start),
        format!(
            " not yet listed the test files of revision {}, so new {group} test files are not counted.",
            s.revision
        )
    ]
}

fn waiting(hold: &Hold) -> String {
    hold.waited_ms.map_or_else(String::new, |ms| {
        let seconds = js::to_fixed(ms / 1000., usize::from(ms % 1000. != 0.));
        format!("after {seconds} s ")
    })
}

fn open_part(names: &Names, noun: &str, state: &str, still: bool, revision: Option<u64>) -> J {
    js![
        names.count(noun),
        names.verb(" is ", " are "),
        if still { "still " } else { "" },
        "not ",
        state,
        revision.map_or_else(String::new, |r| format!(" at revision {r}")),
        ": ",
        names.listed()
    ]
}

fn test_state(f: &Facts) -> &'static str {
    if f.recorded.is_some() {
        "fully matched to the recorded keys"
    } else {
        "current"
    }
}

fn open(hold: &Hold, f: &Facts, s: &Status, command: &J) -> Result<Vec<J>> {
    let Cause::Open {
        tests,
        refining,
        lint,
    } = &hold.cause
    else {
        return Err(Error::InvalidQuery);
    };
    let required = f.required();
    let mut groups = HashMap::<_, Names>::new();
    if required.open_tests.len() != f.open_files().len() {
        return Err(Error::InvalidQuery);
    }
    for (group, id) in required.open_tests.iter().zip(f.open_files()) {
        let name = path(id)?;
        groups.entry(*group).or_default().add(|| name);
    }
    for file in &f.sides.open {
        groups.entry(file.group).or_default().add(|| subject(file));
    }
    let mut lines = vec![];
    let waited = hold.waited_ms.is_some();
    let after = waiting(hold);
    for &group in tests.iter().chain(lint) {
        let is_test = tests.contains(&group);
        let mut line = js![policy(group), " and ", after];
        if let Some(names) = groups.get(group) {
            let (noun, state) = if is_test {
                (format!("{group} test file"), test_state(f))
            } else {
                ("lint check".into(), "linted")
            };
            line.push_js(&open_part(names, &noun, state, waited, Some(hold.revision)));
            line.push_str(".");
            if is_test && waited {
                let (running, counts) = f.pending_before(group);
                line.push_js(&predecessors(
                    &hold.pending_before(group, &required, running, &counts),
                ));
                if *refining {
                    line.push_str(" ");
                    line.push_js(&unlisted(s, group, true));
                }
            }
        } else if is_test && *refining && required.open_tests.is_empty() {
            line.push_js(&unlisted(s, group, false));
        } else {
            return Err(Error::InvalidQuery);
        }
        lines.push(js![
            line,
            " ",
            run(group, command),
            if waited {
                " waits for their results."
            } else {
                " runs them and waits for their results."
            }
        ]);
    }
    Ok(lines)
}

pub(super) fn failed(
    hold: &Hold,
    owners: &[&str],
    checks: &[CheckId],
    findings: &[LintFile],
    blocking: Option<&str>,
    basis: Option<(&Recorded, &[usize])>,
) -> Result<Vec<J>> {
    let Cause::Failed {
        tests,
        lint,
        blocking_lint,
    } = &hold.cause
    else {
        return Err(Error::InvalidQuery);
    };
    let mut groups = HashMap::<_, Names>::new();
    if hold.waited_ms.is_some() {
        if owners.len() != checks.len() {
            return Err(Error::InvalidQuery);
        }
        // The indices and failures are both in state order. Join once, not
        // by group or display name; another failure may already be told.
        let mut recorded = basis.map(|(r, indices)| (r.failures.iter(), indices));
        for (i, (group, check)) in owners.iter().zip(checks).enumerate() {
            let names = groups.entry(*group).or_default();
            if let Some((failures, indices)) = &mut recorded {
                let index = indices.get(i).ok_or(Error::InvalidQuery)?;
                let f = failures
                    .find(|f| f.state_index == *index)
                    .ok_or(Error::InvalidQuery)?;
                if f.class != RecordedClass::Matched || &f.check != check {
                    return Err(Error::InvalidQuery);
                }
                names.add(|| recorded::subject(f, true));
            } else {
                names.add(|| format_check(check));
            }
        }
        for f in findings {
            groups.entry(f.group).or_default().add(|| subject(f));
        }
    }
    let mut lines = vec![];
    for &group in tests.iter().chain(lint) {
        let names = groups.get(group).ok_or(Error::InvalidQuery)?;
        if basis.is_some() {
            let count = if tests.contains(&group) {
                names.count("matched failure")
            } else {
                format!("{} with lint findings", names.count("file"))
            };
            lines.push(js![
                policy(group),
                format!(
                    ". Recorded for {} at revision {}: ",
                    ran(group),
                    hold.revision
                ),
                count,
                ": ",
                names.listed(),
                "."
            ]);
            continue;
        }
        let (noun, action) = if tests.contains(&group) {
            ("check", names.verb("fails", "fail"))
        } else {
            (
                "file",
                names.verb("has lint findings", "have lint findings"),
            )
        };
        lines.push(js![
            policy(group),
            " and ",
            ran(group),
            format!(" ran at revision {}: ", hold.revision),
            names.count(noun),
            " ",
            action,
            ": ",
            names.listed(),
            "."
        ]);
    }
    if *blocking_lint {
        lines.push(evidence(blocking)?);
    }
    Ok(lines)
}

pub(super) fn reason(
    hold: &Hold,
    f: &Facts,
    s: &Status,
    command: &J,
    checks: &[CheckId],
) -> Result<J> {
    if i64::try_from(hold.revision) != Ok(s.revision) || hold.groups.is_empty() {
        return Err(Error::InvalidQuery);
    }
    let mut lines = match hold.cause {
        Cause::Open { .. } => open(hold, f, s, command)?,
        Cause::Failed { .. } => failed(
            hold,
            f.required().untold_tests,
            checks,
            &f.sides.untold,
            f.sides.required_reason.as_deref(),
            f.recorded.as_ref().map(|r| (r, f.untold_indices())),
        )?,
    };
    if lines.is_empty() {
        return Err(Error::InvalidQuery);
    }
    if hold.last {
        lines.push(last_hold(&hold.groups, command));
    }
    Ok(js::join(&lines, "\n"))
}

pub(super) fn stopped(f: &Facts, revision: u64, start: J) -> Result<J> {
    let mut tests = Names::default();
    for id in f.open_files() {
        let name = path(id)?;
        tests.add(|| name);
    }
    let mut lint = Names::default();
    for file in &f.sides.open {
        lint.add(|| subject(file));
    }
    let mut parts = vec![];
    if !tests.empty() {
        parts.push(open_part(&tests, "test file", test_state(f), false, None));
    }
    if !lint.empty() {
        parts.push(open_part(&lint, "lint check", "linted", false, None));
    }
    if parts.is_empty() {
        if !f.required().refining {
            return Err(Error::InvalidQuery);
        }
        parts.push(format!("the test files of revision {revision} are not all listed").into());
    }
    Ok(js![
        "Squeal: the daemon is stopped by request, so Stop does not hold for the checks it requires: ",
        format!("at revision {revision}, "),
        js::join(&parts, "; "),
        ". `",
        start,
        "` starts a daemon, which runs them."
    ])
}
