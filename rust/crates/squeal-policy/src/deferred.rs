//! Spec 026 D1.1: whether every runner's keying is deferred (`keyingDeferred` and
//! `runnerKeyingDeferred` in `src/core/scheduler/deferred-keying.ts`), over the resolved groups.
//! `daemonExits` reads it (`squeal ps`'s daemon settings, row 032-20).

use squeal_json::{JsString, Object, Value};

use crate::groups::{Groups, ResolvedGroup, Select};
use crate::runners::Kind;

/// `CHECK_RUNNERS`: the runners a test group can name, by their `squeal.config.json` key.
const CHECK_RUNNERS: [&str; 3] = ["vitest", "nodeTest", "pytest"];

/// `keyingDeferred(policy)`: every runner's keying is deferred. The error is the one
/// `resolveGroups` throws for a glob that does not compile, which a settled policy never holds.
pub fn keying_deferred(policy: &Object) -> Result<bool, JsString> {
    let groups = Groups::of(policy)?.groups;
    Ok(CHECK_RUNNERS
        .iter()
        .all(|runner| runner_keying_deferred(policy, &groups, runner)))
}

/// `runnerKeyingDeferred`: a group can own one of the runner's files unless an earlier group
/// takes every file the runner has; one at `edit` or `pause` makes it eager.
fn runner_keying_deferred(policy: &Object, groups: &[ResolvedGroup], runner: &str) -> bool {
    let entries = entry_names(policy, runner);
    if entries.as_ref().is_some_and(Vec::is_empty) {
        return true;
    }
    let mut taken: Vec<JsString> = Vec::new();
    for group in groups {
        if !owns_any(group, runner) {
            continue;
        }
        if group.at == "edit" || group.at == "pause" {
            return false;
        }
        let Select::Tests { project, tests, .. } = &group.select else {
            continue;
        };
        if tests.is_some() {
            continue;
        }
        let Some(project) = project else {
            return true;
        };
        if !taken.contains(project) {
            taken.push(project.clone());
        }
        if entries
            .as_ref()
            .is_some_and(|names| names.iter().all(|n| taken.contains(n)))
        {
            return true;
        }
    }
    true
}

/// `ownsAny`: a lint group owns no test file, a tests group its runner's, a default group any.
fn owns_any(group: &ResolvedGroup, runner: &str) -> bool {
    match &group.select {
        Select::Lint => false,
        Select::Tests { runner: own, .. } => own == runner,
        Select::Marked(_) => true,
    }
}

/// `entryNames`: the names of the runner's listed entries; `None` for Vitest, which lists none.
fn entry_names(policy: &Object, runner: &str) -> Option<Vec<JsString>> {
    let kind = [Kind::NodeTest, Kind::Pytest, Kind::Jest]
        .into_iter()
        .find(|kind| kind.key() == runner)?;
    Some(
        kind.projects(policy)
            .map(|entry| {
                entry
                    .get("name")
                    .and_then(Value::as_js_str)
                    .cloned()
                    .unwrap_or_default()
            })
            .collect(),
    )
}
