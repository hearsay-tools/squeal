//! Classify the validated selection before timing it. Formatting, cloning
//! the status and writing the response are not part of the wait.
use super::*;
use squeal_text::check::CheckId;
use std::collections::{HashMap, HashSet};

pub(super) enum Verdict {
    Pass,
    Fail,
    None(&'static str),
}

pub(super) struct Decision<'a> {
    pub outcome: &'static str,
    pub verdict: Verdict,
    pub counts: [i64; 4],
    pub unlisted: bool,
    pub failures: Vec<(&'a Value, CheckId)>,
}

impl<'a> Decision<'a> {
    /// One clock sample for both eligibility and reporting. Never replace
    /// a real reason, or change the cut just because its decision was late.
    pub fn wait(a: &'a Answer, limit: Duration, now: impl FnOnce() -> Instant) -> (Self, Duration) {
        let mut decision = Self::classify(a);
        let elapsed = now().duration_since(a.start);
        if matches!(decision.verdict, Verdict::Pass | Verdict::Fail)
            && (elapsed >= limit || decision.outcome == "timeout")
        {
            decision.outcome = "timeout";
            decision.verdict = Verdict::None("deadline");
        }
        (decision, elapsed)
    }

    pub fn classify(a: &'a Answer) -> Self {
        let sel = &a.selected;
        let mut counts = [0; 4];
        for f in sel.files.iter().filter(|f| !f.left()) {
            counts[f.state.index()] += 1;
        }
        let unlisted = yes(&a.status["runnerPartPending"])
            || !sel.listed(&a.status)
            || yes(&a.status["awaitingInstall"]);
        let failures = selected_failures(sel, list(&a.status["knownFailures"]));
        let focused = sel.focus.as_ref().map(|focus| {
            list(&focus["testFiles"])
                .iter()
                .any(|f| n(&f["count"]["failed"]) > 0)
        });
        // A failed runner may own a path that no listed file holds (003-52).
        let open = !sel.unmatched.is_empty() || !sel.not_run.is_empty();
        let unmatched = if sel.failed && (!sel.unexplained().is_empty() || !open) {
            "runner-failed"
        } else if !sel.not_run.is_empty() {
            "not-run"
        } else {
            "unmatched"
        };
        let verdict = match a.outcome {
            "no-daemon" | "on-hold" | "runner-failed" => Verdict::None(a.outcome),
            _ if !a.synced => Verdict::None(look::REASON),
            _ if unlisted => Verdict::None("unlisted"),
            _ if sel.files.is_empty() => Verdict::None(unmatched),
            _ if counts == [0; 4] => Verdict::None("paused"),
            _ if counts[1] > 0 => Verdict::None("pending"),
            _ if counts[2] + counts[3] > 0 => Verdict::None("not-current"),
            _ if focused == Some(false) => Verdict::None("focused"),
            _ if failures.is_empty() && sel.files.iter().any(|f| f.verdict == Some("fail")) => {
                Verdict::None(look::REASON)
            }
            _ if failures.is_empty() && open => Verdict::None(unmatched),
            _ if focused.is_some() || !failures.is_empty() => Verdict::Fail,
            _ => Verdict::Pass,
        };
        let outcome = if matches!(verdict, Verdict::None("paused")) {
            "slow"
        } else if focused.is_some() && a.outcome == "settled" {
            "focused"
        } else {
            a.outcome
        };
        Self {
            outcome,
            verdict,
            counts,
            unlisted,
            failures,
        }
    }
}

/// Keep status order and multiplicity. A setup belongs to the whole project;
/// other checks need an exact path in that project. Files left for a later
/// moment cannot supply either kind of evidence.
fn selected_failures<'a>(sel: &Selection, known: &'a [Value]) -> Vec<(&'a Value, CheckId)> {
    let active = sel
        .files
        .iter()
        .filter(|f| !f.left())
        .map(|f| &f.row.test_file);
    // Avoid allocating an index for a handful of files or failures, including
    // the common clean snapshot. Otherwise avoid a scan per failure.
    let index = (sel.files.len() > 8 && known.len() > 8).then(|| {
        let mut projects: HashMap<&str, HashSet<&str>> = HashMap::new();
        for file in active.clone() {
            projects
                .entry(&file.project)
                .or_default()
                .insert(&file.path);
        }
        projects
    });
    known
        .iter()
        .filter(|f| f["validity"] == "current")
        .filter_map(|f| {
            let check = &f["check"];
            let project = check["project"].as_str()?;
            let setup = check["kind"] == "setup";
            let path = check["testPath"].as_str();
            let selected = match &index {
                Some(projects) => projects
                    .get(project)
                    .is_some_and(|paths| setup || path.is_some_and(|p| paths.contains(p))),
                None => active.clone().any(|file| {
                    file.project == project && (setup || path == Some(file.path.as_str()))
                }),
            };
            if !selected {
                return None;
            }
            Some((f, report::check(f)?))
        })
        .collect()
}
