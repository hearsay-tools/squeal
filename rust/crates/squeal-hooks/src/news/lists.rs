//! Counts and collapsed names. Keep file and setup failures distinct from tests.
use super::{CheckId, Entry, Kind, Outcome, Unread, path};
use squeal_json::JsString;
use squeal_text::{
    check::format_check,
    detail::checks::{CheckCounts, check_parts_text},
    js,
    words::{cap, plural, shell_word},
};
use std::collections::{HashMap, HashSet};

pub(super) fn name(c: &CheckId) -> JsString {
    cap(&format_check(c), 300.)
}

pub(super) fn parts(checks: &[&CheckId], failed: bool) -> String {
    let mut counts = CheckCounts {
        tests: 0.,
        test_files: 0.,
        setups: None,
    };
    for c in checks {
        match c {
            CheckId::Test { .. } => counts.tests += 1.,
            CheckId::File { .. } => counts.test_files += 1.,
            CheckId::Setup { .. } => *counts.setups.get_or_insert(0.) += 1.,
        }
    }
    check_parts_text(
        counts,
        if failed {
            "that did not load"
        } else {
            "loaded"
        },
    )
}

pub(super) fn names(checks: &[&CheckId], failed: bool) -> Vec<JsString> {
    let all = || checks.iter().map(|c| name(c)).collect();
    if checks.len() <= 5 {
        return all();
    }
    let mut files = HashMap::<_, Vec<_>>::new();
    for &c in checks {
        let project = match c {
            CheckId::Test { project, .. }
            | CheckId::File { project, .. }
            | CheckId::Setup { project, .. } => project,
        };
        let file = if project.is_empty() {
            path(c).clone()
        } else {
            js!["[", project, "] ", path(c)]
        };
        files.entry(file).or_default().push(c);
    }
    if files.len().min(11) >= checks.len() {
        return all();
    }
    let mut files: Vec<_> = files.into_iter().collect();
    files.sort_by(|(a, m), (b, n)| n.len().cmp(&m.len()).then_with(|| a.cmp(b)));
    let mut lines: Vec<_> = files
        .iter()
        .take(10)
        .map(|(file, list)| js![parts(list, failed), " in ", file])
        .collect();
    if files.len() > 10 {
        let rest: Vec<_> = files[10..]
            .iter()
            .flat_map(|(_, list)| list.iter().copied())
            .collect();
        lines.push(js![
            "and ",
            plural((files.len() - 10) as f64, "more test file"),
            " (",
            parts(&rest, failed),
            ")"
        ]);
    }
    lines
}

pub(super) fn paths<'a>(checks: &[&'a CheckId]) -> Vec<&'a JsString> {
    let mut seen = HashSet::new();
    checks
        .iter()
        .map(|c| path(c))
        .filter(|p| seen.insert(*p))
        .collect()
}

pub(super) struct Block<'a> {
    pub text: JsString,
    pub checks: Vec<&'a CheckId>,
    pub shown: &'static str,
}
impl<'a> Block<'a> {
    pub fn new(
        shown: &'static str,
        checks: Vec<&'a CheckId>,
        mut head: JsString,
        lines: Vec<JsString>,
    ) -> Self {
        for line in lines {
            head.push_str("\n      ");
            head.push_js(&line);
        }
        Self {
            text: head,
            checks,
            shown,
        }
    }
}

pub(super) fn resolved<'a>(
    entries: &[Entry<'a>],
    (still, unread): (&[&CheckId], Unread),
    revision: i64,
    retired: bool,
    pointed: &mut bool,
) -> Vec<Block<'a>> {
    let kind = if retired {
        Kind::FailRetired
    } else {
        Kind::FailToPass
    };
    let shown = if retired { "RESOLVED" } else { "PASS" };
    let rows: Vec<_> = entries.iter().filter(|e| e.kind == kind).collect();
    if rows.len() <= 5 {
        return rows
            .iter()
            .map(|e| {
                let mut lines = if retired {
                    vec!["FAIL -> no longer reported by the runner".into()]
                } else {
                    vec!["FAIL -> PASS".into()]
                };
                if !retired {
                    lines.extend(e.summary().map(|s| cap(s, 300.)));
                    lines.extend(e.at(true));
                    lines.extend(e.recovery(revision));
                    e.notes(&mut lines, pointed);
                }
                Block::new(shown, vec![e.check], js![shown, "  ", name(e.check)], lines)
            })
            .collect();
    }
    let checks: Vec<_> = rows.iter().map(|e| e.check).collect();
    let mut lines = names(&checks, false);
    let mut failing = names(still, true);
    // As long as their names would be, so that many of them never take the
    // place of the tests that recovered (032-668).
    let long = failing.len() + unread.files.min(unread.checks).min(11);
    if long < lines.len() {
        if unread.checks > 0 {
            let n = plural(unread.checks as f64, "check");
            failing.push(js![n, " in test files not read for this message"]);
        }
        let count = if still.is_empty() || unread.checks > 0 {
            (still.len() + unread.checks).to_string()
        } else {
            format!("{} ({})", still.len(), parts(still, true))
        };
        failing.insert(0, format!("still failing: {count}").into());
        lines = failing;
    }
    let action = if retired {
        "no longer reported by the runner (FAIL -> RESOLVED)"
    } else {
        "recovered (FAIL -> PASS)"
    };
    let head = format!(
        "{shown}  {} checks {action}: {}",
        checks.len(),
        parts(&checks, false)
    );
    vec![Block::new(shown, checks, head.into(), lines)]
}

pub(super) fn unknowns<'a>(entries: &[Entry<'a>], command: &JsString) -> Vec<Block<'a>> {
    let mut index = HashMap::new();
    let mut groups = Vec::<(JsString, Vec<_>)>::new();
    for e in entries.iter().filter(|e| e.kind == Kind::ToUnknown) {
        let reason = e
            .summary()
            .cloned()
            .unwrap_or_else(|| "no trusted result".into());
        let i = *index.entry(reason.clone()).or_insert_with(|| {
            groups.push((reason, vec![]));
            groups.len() - 1
        });
        groups[i].1.push(e);
    }
    groups
        .into_iter()
        .map(|(reason, group)| {
            let checks: Vec<_> = group.iter().map(|e| e.check).collect();
            let files = paths(&checks);
            let head = format!(
                "UNKNOWN  {} ({}) in {}",
                plural(checks.len() as f64, "check"),
                parts(&checks, false),
                plural(files.len() as f64, "test file")
            );
            let counts = [Outcome::Pass, Outcome::Fail]
                .into_iter()
                .filter_map(|o| {
                    let from: Vec<_> = group
                        .iter()
                        .filter(|e| e.from == Some(o))
                        .map(|e| e.check)
                        .collect();
                    (!from.is_empty())
                        .then(|| format!("{} -> UNKNOWN ({})", o.upper(), parts(&from, false)))
                })
                .collect::<Vec<_>>()
                .join(", ");
            let mut listed = js::join(
                &files.iter().take(5).copied().cloned().collect::<Vec<_>>(),
                ", ",
            );
            if files.len() > 5 {
                listed.push_str(&format!(
                    " and {}",
                    plural((files.len() - 5) as f64, "more file")
                ));
            }
            let why = js![
                "Full reason: ",
                command,
                " why ",
                shell_word(&name(checks[0]))
            ];
            Block::new(
                "UNKNOWN",
                checks,
                head.into(),
                vec![counts.into(), cap(&reason, 300.), listed, why],
            )
        })
        .collect()
}
