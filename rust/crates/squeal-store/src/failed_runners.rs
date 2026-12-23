//! The runners of a worktree that could not start or list (003 D7, 003-52): one `meta` row,
//! `failed-runners.<worktree id>`. The daemon writes it when a runner fails and deletes it in the
//! transaction that publishes the listing of every runner. An older store has no such row and an
//! older daemon does not read it, so no row means that no runner is known to be failed.

use squeal_json::{Object, Value, object, parse, to_string};

use crate::{Snapshot, StoreError};

/// The `meta` key of a worktree's failed runners.
pub fn key(worktree_id: &str) -> String {
    format!("failed-runners.{worktree_id}")
}

/// One runner with no listing, because it failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedRunner {
    pub runner: String,
    /// The configured project; `None` for a runner that names its own (Vitest).
    pub project: Option<String>,
    pub reason: String,
}

/// The `runner` of a failure that no single runner has: the settings configure none.
pub const EVERY: &str = "*";

impl FailedRunner {
    pub fn every(reason: String) -> Self {
        Self {
            runner: EVERY.into(),
            project: None,
            reason,
        }
    }

    fn object(&self) -> Object {
        let mut o = Object::new();
        o.insert("runner", &self.runner);
        if let Some(project) = &self.project {
            o.insert("project", project);
        }
        o.insert("reason", &self.reason);
        o
    }

    /// As status reports it: `message` is the sentence every text form prints.
    pub fn json(&self) -> Value {
        let mut o = self.object();
        o.insert("message", self.text());
        Value::Object(o)
    }

    fn of(value: &Value) -> Option<Self> {
        Some(Self {
            runner: value["runner"].as_str()?.to_owned(),
            project: value["project"].as_str().map(str::to_owned),
            reason: value["reason"].as_str()?.to_owned(),
        })
    }

    /// `the vitest runner could not list its test files: <reason>`.
    pub fn text(&self) -> String {
        if self.runner == EVERY {
            return format!("no runner could list its test files: {}", self.reason);
        }
        let project = match &self.project {
            Some(project) => format!(" of project {project}"),
            None => String::new(),
        };
        format!(
            "the {} runner{project} could not list its test files: {}",
            self.runner, self.reason
        )
    }
}

/// The row: the failed runners and the stored files that wait for them.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FailedRunners {
    pub runners: Vec<FailedRunner>,
    /// The projects of the files they listed before. Those files keep a key row without a key.
    pub projects: Vec<String>,
    /// How many such files there are. The daemon's own listing does not hold them.
    pub files: i64,
}

impl FailedRunners {
    pub fn is_empty(&self) -> bool {
        self.runners.is_empty()
    }

    pub fn encode(&self) -> String {
        let runners = self.runners.iter().map(|r| Value::Object(r.object()));
        let runners: Vec<_> = runners.collect();
        to_string(&object! {
            "v" => 1, "runners" => runners, "projects" => self.projects.clone(),
            "files" => self.files
        })
    }

    /// None for a row of another shape: a reader must not fail on it.
    fn decode(text: &str) -> Option<Self> {
        let value = parse(text).ok().filter(|v| v["v"] == 1)?;
        Some(Self {
            runners: value["runners"]
                .as_array()?
                .iter()
                .map(FailedRunner::of)
                .collect::<Option<_>>()?,
            projects: value["projects"]
                .as_array()?
                .iter()
                .map(|p| p.as_str().map(str::to_owned))
                .collect::<Option<_>>()?,
            files: value["files"].as_i64()?,
        })
    }

    pub fn read(s: &Snapshot<'_>, worktree_id: &str) -> Result<Self, StoreError> {
        let row = s.meta(&key(worktree_id))?;
        Ok(row.and_then(|r| Self::decode(&r)).unwrap_or_default())
    }

    /// Every failed runner and its reason, as one clause; `None` when none is failed.
    pub fn text(&self) -> Option<String> {
        joined(self.runners.iter())
    }

    /// Why a stored file of `project` has no key; `None` when its runner is not failed.
    pub fn why(&self, project: &str) -> Option<String> {
        if !self.projects.iter().any(|p| p == project) {
            return None;
        }
        let own = |r: &&FailedRunner| r.project.as_deref() == Some(project);
        joined(self.runners.iter().filter(own))
            .or_else(|| joined(self.runners.iter().filter(|r| r.project.is_none())))
    }
}

fn joined<'a>(runners: impl Iterator<Item = &'a FailedRunner>) -> Option<String> {
    let texts: Vec<_> = runners.map(FailedRunner::text).collect();
    (!texts.is_empty()).then(|| texts.join("; "))
}

#[test]
fn the_row_round_trips_and_names_the_runner_of_each_project() {
    let runner = |runner: &str, project: Option<&str>, reason: &str| FailedRunner {
        runner: runner.into(),
        project: project.map(str::to_owned),
        reason: reason.into(),
    };
    let row = FailedRunners {
        runners: vec![
            runner("vitest", None, "Cannot find package 'vitest'"),
            runner("pytest", Some("py"), "no python3"),
        ],
        projects: vec!["py".into(), "web".into()],
        files: 3,
    };
    assert_eq!(FailedRunners::decode(&row.encode()), Some(row.clone()));
    assert_eq!(
        row.why("py").unwrap(),
        "the pytest runner of project py could not list its test files: no python3"
    );
    assert_eq!(
        row.why("web").unwrap(),
        "the vitest runner could not list its test files: Cannot find package 'vitest'"
    );
    assert_eq!(row.why("app"), None);
    assert_eq!(FailedRunners::default().text(), None);
    let odd = [String::new(), "[1]".into(), to_string(&object! {"v" => 2})];
    for text in odd {
        assert_eq!(FailedRunners::decode(&text), None, "{text}");
    }
}
