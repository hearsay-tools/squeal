//! 032-1177. A failed start certifies a project setup, not its tests. The
//! writer resolves a successful start against this worktree's failing setups.
use super::*;
use squeal_keys::failure::describe_runner_failure;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub struct Setups {
    pub started: BTreeSet<String>,
    pub failed: Vec<(TestFileRef, State)>,
    /// They failed too, but what all their files in the run read has moved since.
    /// It is recorded only when nothing starts them again by itself.
    pub moved: Vec<(TestFileRef, State)>,
}

impl Setups {
    pub fn none_failed(&self) -> bool {
        self.failed.is_empty() && self.moved.is_empty()
    }

    /// Who waits for these files must hear why, unless a new start is on its way.
    pub(super) fn tell(&mut self, again: impl Fn(&str) -> bool) {
        let moved = std::mem::take(&mut self.moved);
        let (wait, tell) = moved.into_iter().partition(|(f, _)| again(&f.project));
        self.moved = wait;
        self.failed.extend::<Vec<_>>(tell);
    }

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
    let (mut active, mut moved) = (BTreeSet::new(), BTreeSet::new());
    for f in files.iter() {
        if listed.remove(&f.file) {
            let name = f.file.project.clone();
            tier.insert(name.clone());
            if f.decision == Decision::NotStarted {
                active.insert(name);
            } else if matches!(f.decision, Decision::Stale | Decision::Unstable) {
                moved.insert(name);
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
        moved.retain(|name| named.contains(name.as_str()));
        // Vitest aborted the entire request. Requeue the other projects as
        // an interrupted tail, never the setup that just failed.
        if !active.is_empty() || !moved.is_empty() {
            for f in files.iter_mut() {
                if f.decision == Decision::NotStarted
                    && tier.contains(&f.file.project)
                    && !named.contains(f.file.project.as_str())
                {
                    f.decision = Decision::Cancelled;
                }
            }
        }
    }
    // None of their tests ran, so this is no refused run of them.
    let refused = |f: &&mut FileOutcome| matches!(f.decision, Decision::Stale | Decision::Unstable);
    for f in files.iter_mut().filter(refused) {
        if moved.contains(&f.file.project) {
            (f.decision, f.cause) = (Decision::NotStarted, None);
            f.states.clear();
            f.transitions.clear();
        }
    }
    moved.retain(|name| !active.contains(name));
    let told = |of: BTreeSet<String>| {
        let of = of.into_iter();
        of.map(|name| (TestFileRef::new(name, path), state.clone()))
            .collect()
    };
    Some(Setups {
        moved: told(moved),
        failed: told(active),
        started: BTreeSet::new(),
    })
}
