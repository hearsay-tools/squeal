//! [`PolicyView`] computed from a worktree's `squeal.config.json` and its root (row 032-15):
//! `squeal_policy::facts` computes each fact as TypeScript's functions do, and this adapter
//! gives them the types the sections read.

use std::path::Path;

use squeal_json::JsString;
use squeal_policy::facts::PolicyFacts as Facts;
use squeal_policy::{LoadedPolicy, ResolvedGroup, load_policy};

use crate::input::{Group, PolicyView, SlowFacts};
use crate::model::TestFileRef;

/// The policy facts of one root, computed.
#[derive(Debug, Clone)]
pub struct PolicyFacts {
    facts: Facts,
    groups: Vec<Group>,
    slow: Option<SlowFacts>,
    listing_runners: Vec<String>,
    on_start: String,
    slow_trigger: String,
}

/// A group name, moment or `after` entry, which the loader admits only as a word (`NAME`, one
/// of `CHECK_MOMENTS`, a group's name): well-formed, so read without loss.
fn word(text: &JsString) -> String {
    text.to_string_lossy().into_owned()
}

fn group(group: &ResolvedGroup) -> Group {
    Group {
        name: word(&group.name),
        index: group.index.map(|i| i as i64),
        at: word(&group.at),
        after: group.after.iter().map(word).collect(),
        quiet_ms: group.quiet_ms,
        select: group.select_kind().to_owned(),
        stop_requires: group.stop_requires,
    }
}

impl PolicyFacts {
    /// `readPolicy(root)` and the facts of it at `root`.
    pub fn read(root: &Path) -> Result<Self, JsString> {
        Self::of(root, &load_policy(root))
    }

    /// The facts of `loaded` at `root`; the error is a glob's that does not compile, which a
    /// settled policy never holds.
    pub fn of(root: &Path, loaded: &LoadedPolicy) -> Result<Self, JsString> {
        let facts = Facts::of(root, loaded)?;
        let slow = facts.slow().map(|view| SlowFacts {
            slow_globs: view.globs.clone(),
            stop_wait_ms: view.stop_wait_ms,
            max_holds: view.max_holds,
            pauses_only: view.pauses_only,
        });
        Ok(Self {
            groups: facts.groups().iter().map(group).collect(),
            slow,
            listing_runners: facts
                .listing_runners()
                .iter()
                .map(|kind| kind.name().to_owned())
                .collect(),
            // One of `lookup-only` and `lookup-then-run-missing`, `continuous` and `idle`.
            on_start: word(facts.baseline_on_start()),
            slow_trigger: word(facts.slow_trigger()),
            facts,
        })
    }
}

fn units(path: &str) -> Vec<u16> {
    path.encode_utf16().collect()
}

impl PolicyView for PolicyFacts {
    fn checks(&self) -> bool {
        self.facts.checks()
    }
    fn slow(&self) -> Option<&SlowFacts> {
        self.slow.as_ref()
    }
    fn groups(&self) -> &[Group] {
        &self.groups
    }
    fn group_of(&self, file: &TestFileRef) -> &str {
        &self.groups[self.facts.owner_of(&file.project, &units(&file.path))].name
    }
    fn is_slow(&self, file: &TestFileRef) -> bool {
        self.facts.is_slow(&file.project, &units(&file.path))
    }
    fn stop_wait_bound_ms(&self) -> f64 {
        self.facts.stop_wait_bound_ms()
    }
    fn slow_max_parallel(&self) -> f64 {
        self.facts.slow_max_parallel()
    }
    fn listing_runners(&self) -> &[String] {
        &self.listing_runners
    }
    fn baseline_on_start(&self) -> &str {
        &self.on_start
    }
    fn runner_timeout_ms(&self) -> Option<f64> {
        self.facts.runner_timeout_ms()
    }
    fn slow_trigger(&self) -> &str {
        &self.slow_trigger
    }
    fn runner_kind(&self, project: &str) -> &str {
        self.facts.runner_kind(project).id()
    }
}
