//! The runner kinds as data (`RUNNER_KINDS`, `kindOfProject`, `listedKinds` and `projectsOf` in
//! `src/core/types/runner-kinds.ts`) over the settled policy.

use squeal_json::{Object, Value};

/// A runner kind (`RunnerKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Vitest,
    NodeTest,
    Pytest,
    Jest,
}

/// The kinds `squeal.config.json` lists projects of, in `KINDS` order.
pub(crate) const LISTED: [Kind; 3] = [Kind::NodeTest, Kind::Pytest, Kind::Jest];

impl Kind {
    /// Its id: `vitest`, `node-test`, `pytest` or `jest`.
    pub fn id(self) -> &'static str {
        match self {
            Kind::Vitest => "vitest",
            Kind::NodeTest => "node-test",
            Kind::Pytest => "pytest",
            Kind::Jest => "jest",
        }
    }

    /// Its `squeal.config.json` key (`RUNNER_KINDS[kind].key`).
    pub fn key(self) -> &'static str {
        match self {
            Kind::Vitest => "vitest",
            Kind::NodeTest => "nodeTest",
            Kind::Pytest => "pytest",
            Kind::Jest => "jest",
        }
    }

    /// Its name in Squeal's texts (`RUNNER_KINDS[kind].name`).
    pub fn name(self) -> &'static str {
        match self {
            Kind::Vitest => "Vitest",
            Kind::NodeTest => "node:test",
            Kind::Pytest => "pytest",
            Kind::Jest => "Jest",
        }
    }

    /// Whether its runs give coverage records (`RECORDING_RUNNERS`). The one
    /// place that says it. A source that a file of another one loads is unknown.
    pub fn records_coverage(self) -> bool {
        match self {
            Kind::Vitest | Kind::NodeTest | Kind::Jest => true,
            Kind::Pytest => false,
        }
    }

    /// Whether the files of its environment run in the process of each test
    /// file (`IN_PROCESS_ENVIRONMENTS`), so each of them loads those files too.
    pub fn environment_in_process(self) -> bool {
        match self {
            Kind::NodeTest | Kind::Pytest => true,
            Kind::Vitest | Kind::Jest => false,
        }
    }

    /// `projectsOf(policy, kind)`: the entries the policy lists; none for Vitest.
    pub(crate) fn projects(self, policy: &Object) -> impl Iterator<Item = &Object> {
        let list = match self {
            Kind::Vitest => None,
            _ => policy.get(self.key()).and_then(Value::as_array),
        };
        list.into_iter().flatten().filter_map(Value::as_object)
    }
}

/// `kindOfProject(policy, project)`: the listed kind whose list names `project`, else Vitest.
pub(crate) fn kind_of_project(policy: &Object, project: &str) -> Kind {
    LISTED
        .into_iter()
        .find(|kind| {
            kind.projects(policy).any(|p| {
                p.get("name")
                    .and_then(Value::as_js_str)
                    .is_some_and(|n| *n == project)
            })
        })
        .unwrap_or(Kind::Vitest)
}

/// `listedKinds(policy)`: the listed kinds with at least one project.
pub(crate) fn listed_kinds(policy: &Object) -> Vec<Kind> {
    LISTED
        .into_iter()
        .filter(|kind| {
            policy
                .get(kind.key())
                .and_then(Value::as_array)
                .is_some_and(|list| !list.is_empty())
        })
        .collect()
}
