//! The shared edit-denial suffix and test-command-reason.ts, preserving listing and state order.
use super::{Live, Outcome};
use squeal_json::JsString;
use squeal_text::{
    check::format_check, detail::identity::short_commit, js, js::join, words::plural,
    work::test_frame::at_text,
};
use std::collections::HashMap;

pub(super) fn edit(tool: &str, delta: &JsString) -> JsString {
    js![
        delta,
        "\n\nSqueal policy interrupt.onRegression denied this ",
        tool,
        " call, so the edit was not applied. The same call can be re-issued; this regression does not deny again."
    ]
}

// Like a JS Map, aggregate equal labels without reordering the first occurrences.
#[derive(Default)]
struct Counts {
    order: Vec<JsString>,
    by_label: HashMap<JsString, usize>,
}
impl Counts {
    fn add(&mut self, label: JsString) {
        let count = self.by_label.entry(label.clone()).or_default();
        if *count == 0 {
            self.order.push(label);
        }
        *count += 1;
    }
    fn render(&self, format: impl Fn(&JsString, usize) -> JsString) -> JsString {
        join(
            &self
                .order
                .iter()
                .map(|name| format(name, self.by_label[name]))
                .collect::<Vec<_>>(),
            ", ",
        )
    }
}

fn files_text(live: &Live<'_>, selected: &[usize]) -> JsString {
    let paths = selected.iter().map(|&i| &live.listing.files[i].path);
    if selected.len() <= 10 {
        return join(&paths.cloned().collect::<Vec<_>>(), ", ");
    }
    let mut dirs = Counts::default();
    for path in paths {
        let slash = path
            .units()
            .enumerate()
            .filter(|(_, u)| *u == u16::from(b'/'))
            .map(|(i, _)| i)
            .last();
        dirs.add(slash.map_or_else(|| "./".into(), |i| path.slice(0, i + 1)));
    }
    dirs.render(|name, n| js![name, format!(" ({n})")])
}

pub(super) fn test(live: &Live<'_>, selected: &[usize]) -> JsString {
    let (mut passed, mut skipped, mut failed, mut inherited) = (0, 0, 0, 0);
    let mut sources = Counts::default();
    let mut failures = Vec::new();
    for state in selected.iter().flat_map(|&i| live.evidence[i].states) {
        if let Some(origin) = &state.inherited {
            inherited += 1;
            sources.add(js![
                origin.root.unwrap_or(origin.worktree_id),
                " at ",
                short_commit(origin.commit)
            ]);
        }
        match state.result.outcome {
            Outcome::Pass => passed += 1,
            Outcome::Skip => skipped += 1,
            Outcome::Unknown => unreachable!("checked by FileEvidence"),
            Outcome::Fail => {
                failed += 1;
                failures.push(js!["  FAIL  ", format_check(state.result.check)]);
                if let Some(summary) = state.summary.filter(|s| !s.is_empty()) {
                    failures.push(js!["        ", summary]);
                }
                if let Some(location) = state.location {
                    failures.push(js!["        ", at_text(location, None)]);
                }
            }
        }
    }
    let mut counts = vec![js![plural(passed as f64, "check"), " passed"]];
    if skipped > 0 {
        counts.push(format!("{skipped} skipped").into());
    }
    counts.push(if failed == 0 {
        "no known failures".into()
    } else {
        plural(failed as f64, "known failure").into()
    });
    counts.push(if inherited == 0 {
        "none inherited".into()
    } else {
        js![
            format!("{inherited} inherited ("),
            sources.render(|name, n| js![format!("{n} from "), name]),
            ")"
        ]
    });
    let mut lines = vec![js![
        "The command did not run. Squeal holds current results at revision ",
        live.revision.to_string(),
        " for the ",
        plural(selected.len() as f64, "test file"),
        " it runs (",
        files_text(live, selected),
        "): ",
        join(&counts, ", "),
        "."
    ]];
    lines.extend(failures);
    lines.push("Squeal does not cover typecheck, build, or test suites it is not configured for. Run the command again to run it anyway; it will not be stopped again this session.".into());
    join(&lines, "\n")
}
