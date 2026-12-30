//! 032-1177. A failed start certifies a project setup, not its tests. The
//! writer resolves a successful start against this worktree's failing setups.
use super::*;
use squeal_keys::failure::describe_runner_failure;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub struct Setups {
    pub started: BTreeSet<String>,
    pub failed: Vec<(TestFileRef, State)>,
}

impl Setups {
    pub(super) fn of(
        report: &report::Report<'_>,
        files: &mut [FileOutcome],
        ledger: &Ledger,
        roots: &TempRoots,
    ) -> Self {
        let Some(v) = report.setup_report else {
            return Self::default();
        };
        let held = ledger.head().and_then(|h| h.unmerged.as_ref());
        if held.is_some_and(|paths| !paths.is_empty()) || report.end == End::Invalid {
            return Self::default();
        }
        if let Some(startup) = v.get("startupFailure") {
            return failed(startup, files, roots).unwrap_or_default();
        }
        // A project can start even if its tests then time out or crash. Do
        // not let a foreign project name, a stale selection or a cut heal it.
        let named = v["startedProjects"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect::<HashSet<_>>();
        let mut setups = Self::default();
        for f in files {
            let project = &f.file.project;
            if matches!(f.decision, Decision::Accepted | Decision::Seen)
                || (named.contains(project.as_str())
                    && matches!(
                        f.decision,
                        Decision::TimedOut
                            | Decision::Unknown
                            | Decision::Missing
                            | Decision::Focused
                    ))
            {
                setups.started.insert(project.clone());
            }
        }
        setups
    }
}

fn failed(startup: &Value, files: &mut [FileOutcome], roots: &TempRoots) -> Option<Setups> {
    let path = match startup.get("setupFile")? {
        Value::Null => "",
        value => value.as_str()?,
    };
    if path.contains('\0') {
        return None;
    }
    let error = startup.get("error")?;
    project::error(error)?;
    let location = project::location(error)?;
    let description =
        describe_runner_failure(roots, std::slice::from_ref(error), location.as_ref());
    let state = State {
        check: Check::Setup,
        outcome: Outcome::Fail,
        duration_ms: None,
        location,
        summary: Some(description.summary),
        fingerprint: Some(description.fingerprint),
    };
    // Intersect before filtering stale selections: if a named project moved,
    // never transfer its failure to an unrelated project. As on stable, an
    // owner outside the tier means the whole tier failed to start.
    let mut listed = startup["testFiles"]
        .as_array()?
        .iter()
        .map(TestFileRef::from_json)
        .collect::<Option<HashSet<_>>>()?;
    let mut tier = BTreeSet::new();
    let mut active = BTreeSet::new();
    for f in files.iter() {
        if listed.remove(&f.file) {
            let name = f.file.project.clone();
            tier.insert(name.clone());
            if f.decision == Decision::NotStarted {
                active.insert(name);
            }
        }
    }
    if !listed.is_empty() {
        return None;
    }
    let named = startup["projects"]
        .as_array()?
        .iter()
        .map(Value::as_str)
        .collect::<Option<HashSet<_>>>()?;
    if tier.iter().any(|name| named.contains(name.as_str())) {
        active.retain(|name| named.contains(name.as_str()));
        // Vitest aborted the entire request. Requeue the other projects as
        // an interrupted tail, never the setup that just failed.
        if !active.is_empty() {
            for f in files {
                if f.decision == Decision::NotStarted
                    && tier.contains(&f.file.project)
                    && !named.contains(f.file.project.as_str())
                {
                    f.decision = Decision::Cancelled;
                }
            }
        }
    }
    Some(Setups {
        failed: active
            .into_iter()
            .map(|name| (TestFileRef::new(name, path), state.clone()))
            .collect(),
        started: BTreeSet::new(),
    })
}
