//! Spec 019 D1, D2: the groups of a settled policy in ownership order, and the group that owns a
//! test file (`resolveGroups`, `defaultGroups`, `groupOf` and `selects` in
//! `src/core/daemon/check-groups.ts`; `groupView` in `src/core/scheduler/slow.ts`). Limits and
//! descriptions are left out: no fact reads them.

use squeal_json::{JsString, Object, Value};

use crate::glob_match::InputMatcher;
use crate::runners::{Kind, LISTED};
use crate::text::{number, strings};

/// The default groups' names (`TESTS_GROUP`, `SLOW_GROUP`).
pub const TESTS_GROUP: &str = "tests";
pub const SLOW_GROUP: &str = "slow";

/// A group as `resolveGroups` gives it (`ResolvedGroup`), without its limits and description.
#[derive(Debug, Clone)]
pub struct ResolvedGroup {
    pub name: JsString,
    /// The `checks` entry's index; `None` for a default group.
    pub index: Option<usize>,
    pub at: JsString,
    pub after: Vec<JsString>,
    /// `quietMs`, the JS number.
    pub quiet_ms: f64,
    pub stop_requires: bool,
    pub(crate) select: Select,
}

#[derive(Debug, Clone)]
pub(crate) enum Select {
    Lint,
    Tests {
        /// The runner's `squeal.config.json` key: `vitest`, `nodeTest` or `pytest`.
        runner: JsString,
        project: Option<JsString>,
        tests: Option<InputMatcher>,
    },
    /// A default group: the files marked slow (`true`) or not (`false`).
    Marked(bool),
}

impl ResolvedGroup {
    /// `select.kind`: `lint`, `tests` or `marked`.
    pub fn select_kind(&self) -> &'static str {
        match self.select {
            Select::Lint => "lint",
            Select::Tests { .. } => "tests",
            Select::Marked(_) => "marked",
        }
    }
}

/// What marks a file slow for the default groups: `slow.include`, and the slow `nodeTest` and
/// `pytest` entries by runner and name.
#[derive(Debug, Clone)]
pub(crate) struct Marking {
    pub(crate) include: InputMatcher,
    projects: Vec<(&'static str, JsString)>,
}

/// The policy's groups and the marking its default groups read.
#[derive(Debug, Clone)]
pub(crate) struct Groups {
    pub(crate) groups: Vec<ResolvedGroup>,
    marking: Marking,
}

fn get<'a>(policy: &'a Object, key: &str, field: &str) -> Option<&'a Value> {
    policy.get(key)?.get(field)
}

/// `true` when `value` is the boolean `true` (`x === true`).
pub(crate) fn is_true(value: Option<&Value>) -> bool {
    value.and_then(Value::as_bool) == Some(true)
}

fn js_strings(value: Option<&Value>) -> Vec<JsString> {
    value
        .and_then(strings)
        .map(|list| list.into_iter().cloned().collect())
        .unwrap_or_default()
}

fn text(value: Option<&Value>) -> JsString {
    value
        .and_then(Value::as_js_str)
        .cloned()
        .unwrap_or_default()
}

impl Groups {
    /// `resolveGroups(policy)`: each `checks` entry in order, then `tests` and `slow`.
    pub(crate) fn of(policy: &Object) -> Result<Self, JsString> {
        let include = InputMatcher::new(&js_strings(get(policy, "slow", "include")))?;
        let projects = LISTED
            .iter()
            .filter(|kind| **kind != Kind::Jest)
            .flat_map(|kind| {
                kind.projects(policy)
                    .filter(|p| is_true(p.get("slow")))
                    .map(|p| (kind.key(), text(p.get("name"))))
            })
            .collect();
        let entries = policy.get("checks").and_then(Value::as_array);
        let mut groups = entries
            .into_iter()
            .flatten()
            .enumerate()
            .map(|(index, entry)| resolve_entry(entry, index))
            .collect::<Result<Vec<_>, _>>()?;
        groups.extend(default_groups(policy));
        Ok(Self {
            groups,
            marking: Marking { include, projects },
        })
    }

    pub(crate) fn marking(&self) -> &Marking {
        &self.marking
    }

    /// `groupView(policy).of(ref)`: the index of the first group that selects the test file,
    /// the runner its project's (`runnerOf`); `tests` when none does, which the default groups
    /// never leave.
    pub(crate) fn owner(&self, runner: &str, project: &str, path: &[u16]) -> usize {
        self.groups
            .iter()
            .position(|group| self.selects(&group.select, runner, project, path))
            .or_else(|| {
                self.groups
                    .iter()
                    .position(|g| g.index.is_none() && g.name == TESTS_GROUP)
            })
            .expect("the default tests group")
    }

    fn selects(&self, select: &Select, runner: &str, project: &str, path: &[u16]) -> bool {
        match select {
            Select::Lint => false,
            Select::Tests {
                runner: wanted,
                project: only,
                tests,
            } => {
                *wanted == runner
                    && only.as_ref().is_none_or(|only| *only == project)
                    && tests.as_ref().is_none_or(|m| m.matches_units(path))
            }
            Select::Marked(slow) => {
                let marking = &self.marking;
                let marked = marking
                    .projects
                    .iter()
                    .any(|(key, name)| *key == runner && *name == project)
                    || marking.include.matches_units(path);
                marked == *slow
            }
        }
    }
}

fn resolve_entry(entry: &Value, index: usize) -> Result<ResolvedGroup, JsString> {
    let at = text(entry.get("at"));
    let select = if entry.get("lint").is_some() {
        Select::Lint
    } else {
        let tests = match entry.get("tests") {
            None => None,
            Some(globs) => Some(InputMatcher::new(&js_strings(Some(globs)))?),
        };
        Select::Tests {
            runner: text(entry.get("runner")),
            project: entry.get("project").and_then(Value::as_js_str).cloned(),
            tests,
        }
    };
    Ok(ResolvedGroup {
        name: text(entry.get("name")),
        index: Some(index),
        stop_requires: at == "stop",
        at,
        after: js_strings(entry.get("after")),
        quiet_ms: entry.get("quietMs").and_then(number).unwrap_or(0.0),
        select,
    })
}

/// `defaultGroups(policy)`: `tests` at `edit`; `slow` after it, at `edit` under
/// `slow.trigger: "continuous"`, else at `stop` with `stop.requireSlowSuite` and `pause` without.
pub(crate) fn default_groups(policy: &Object) -> [ResolvedGroup; 2] {
    let continuous = get(policy, "slow", "trigger").and_then(Value::as_str) == Some("continuous");
    let requires = is_true(get(policy, "stop", "requireSlowSuite"));
    let slow_at = match (continuous, requires) {
        (true, _) => "edit",
        (false, true) => "stop",
        (false, false) => "pause",
    };
    let quiet = get(policy, "slow", "quietMs").and_then(number);
    [
        ResolvedGroup {
            name: TESTS_GROUP.into(),
            index: None,
            at: "edit".into(),
            after: Vec::new(),
            quiet_ms: 0.0,
            stop_requires: false,
            select: Select::Marked(false),
        },
        ResolvedGroup {
            name: SLOW_GROUP.into(),
            index: None,
            at: slow_at.into(),
            after: vec![TESTS_GROUP.into()],
            quiet_ms: if continuous {
                quiet.unwrap_or(0.0)
            } else {
                0.0
            },
            stop_requires: requires,
            select: Select::Marked(true),
        },
    ]
}
