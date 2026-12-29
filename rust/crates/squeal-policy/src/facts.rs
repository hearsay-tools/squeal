//! What the status sections read of a worktree's policy, computed from the settled policy and
//! the root (row 032-15). Each fact and its TypeScript function:
//!
//! - [`PolicyFacts::groups`], [`PolicyFacts::group_of`], `groupView(policy)` (`resolveGroups`,
//!   `groupOf`, `runnerOf`);
//! - [`PolicyFacts::slow`], [`PolicyFacts::is_slow`], `slowPolicyView(policy)` (`slowGlobs`,
//!   `slowFiles`, `stopSlowWaitMs`);
//! - [`PolicyFacts::stop_wait_bound_ms`], `stopWaitBoundMs(policy)`;
//! - [`PolicyFacts::listing_runners`], `runsVitest(root, policy)` and `listedKinds(policy)`;
//! - [`PolicyFacts::runner_kind`], `kindOfProject(policy, project)`;
//! - the rest as the policy holds them.
//!
//! The golden contract is `test/contracts/policy-facts/`.

use std::path::Path;

use squeal_json::{JsString, Object, Value};

use crate::LoadedPolicy;
use crate::groups::{Groups, ResolvedGroup, SLOW_GROUP, is_true};
use crate::path::join;
use crate::runners::{Kind, kind_of_project, listed_kinds};
use crate::status::vitest_detected;
use crate::text::number;

/// `STOP_SLOW_WAIT_CAP_MS`: the longest `stop.slowWaitMs` honoured, 59 minutes.
pub const STOP_SLOW_WAIT_CAP_MS: f64 = 3_540_000.0;

/// `slowPolicyView(policy)` without `isSlow`.
#[derive(Debug, Clone, PartialEq)]
pub struct SlowView {
    /// `slowGlobs`: `slow.include`, then each slow `nodeTest` and `pytest` entry's `include`
    /// joined to its `cwd`.
    pub globs: Vec<JsString>,
    /// `stopSlowWaitMs`: the bound when Stop waits for the `slow` group, else `None`.
    pub stop_wait_ms: Option<f64>,
    /// `Math.max(1, stop.maxHolds)`.
    pub max_holds: f64,
    /// `slow.trigger === "idle"`.
    pub pauses_only: bool,
}

/// The facts of one policy at one root.
#[derive(Debug, Clone)]
pub struct PolicyFacts {
    policy: Object,
    groups: Groups,
    slow: Option<SlowView>,
    /// The names of the slow `nodeTest` and `pytest` entries (`slowFiles`' `slowProjects`).
    slow_projects: Vec<JsString>,
    stop_wait_bound_ms: f64,
    listing_runners: Vec<Kind>,
}

fn get<'a>(policy: &'a Object, key: &str, field: &str) -> Option<&'a Value> {
    policy.get(key)?.get(field)
}

fn js_text(value: Option<&Value>) -> Option<&JsString> {
    value.and_then(Value::as_js_str)
}

/// Worktree-relative directories whose test globs must not be diagnosed
/// while no test in the directory is listed (`unlistedProjectDirs`).
pub fn project_dirs(policy: &Object) -> impl Iterator<Item = String> {
    crate::runners::LISTED
        .into_iter()
        .flat_map(|kind| kind.projects(policy))
        .filter_map(|project| {
            let cwd = project.get("cwd").and_then(Value::as_str).or_else(|| {
                let config = project.get("config")?.as_str()?;
                Some(config.rsplit_once('/')?.0)
            })?;
            let dir = crate::path::normalize(&cwd.encode_utf16().collect::<Vec<_>>());
            let dir = String::from_utf16_lossy(&dir);
            let dir = dir.trim_end_matches('/');
            (!dir.is_empty() && dir != ".").then(|| dir.to_owned())
        })
}

impl PolicyFacts {
    /// The facts of `loaded` at `root`. A glob that does not compile is the error TypeScript
    /// throws; the loader has left every such glob out, so a settled policy never gives one.
    pub fn of(root: &Path, loaded: &LoadedPolicy) -> Result<Self, JsString> {
        let policy = loaded.policy.clone();
        let groups = Groups::of(&policy)?;
        let bound = stop_wait_bound(get(&policy, "stop", "slowWaitMs").and_then(number));
        let marked: Vec<&Object> = [Kind::NodeTest, Kind::Pytest]
            .into_iter()
            .flat_map(|kind| kind.projects(&policy))
            .filter(|p| is_true(p.get("slow")))
            .collect();
        let mut globs: Vec<JsString> = get(&policy, "slow", "include")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_js_str)
            .cloned()
            .collect();
        for project in &marked {
            let cwd: Vec<u16> = match js_text(project.get("cwd")) {
                Some(cwd) => cwd.units().collect(),
                None => vec![b'.' as u16],
            };
            let include = project.get("include").and_then(Value::as_array);
            for glob in include.into_iter().flatten().filter_map(Value::as_js_str) {
                let glob: Vec<u16> = glob.units().collect();
                globs.push(JsString::from_utf16(join(&cwd, &glob)));
            }
        }
        let slow_projects = marked
            .iter()
            .filter_map(|p| js_text(p.get("name")).cloned())
            .collect();
        let slow = (!globs.is_empty()).then(|| {
            let max_holds = get(&policy, "stop", "maxHolds").and_then(number);
            let [_, slow_group] = crate::groups::default_groups(&policy);
            SlowView {
                globs,
                stop_wait_ms: slow_group.stop_requires.then_some(bound),
                max_holds: max_holds.map_or(1.0, |x| if x > 1.0 { x } else { 1.0 }),
                pauses_only: get(&policy, "slow", "trigger").and_then(Value::as_str)
                    == Some("idle"),
            }
        });
        let listed = listed_kinds(&policy);
        let runs_vitest = listed.is_empty() || vitest_detected(root);
        let listing_runners = runs_vitest
            .then_some(Kind::Vitest)
            .into_iter()
            .chain(listed.into_iter().filter(|kind| *kind != Kind::Jest))
            .collect();
        Ok(Self {
            policy,
            groups,
            slow,
            slow_projects,
            stop_wait_bound_ms: bound,
            listing_runners,
        })
    }

    /// `policy.checks.length > 0`.
    pub fn checks(&self) -> bool {
        self.policy
            .get("checks")
            .and_then(Value::as_array)
            .is_some_and(|checks| !checks.is_empty())
    }

    /// `groupView(policy).groups`, in ownership order.
    pub fn groups(&self) -> &[ResolvedGroup] {
        &self.groups.groups
    }

    /// `groupView(policy).of({ project, path })`, over the path's UTF-16 code units.
    pub fn group_of(&self, project: &str, path: &[u16]) -> &ResolvedGroup {
        &self.groups.groups[self.owner_of(project, path)]
    }

    /// The index in [`Self::groups`] of [`Self::group_of`].
    pub fn owner_of(&self, project: &str, path: &[u16]) -> usize {
        let runner = kind_of_project(&self.policy, project).key();
        self.groups.owner(runner, project, path)
    }

    /// `slowPolicyView(policy)` without `isSlow`; `None` when no file can be slow.
    pub fn slow(&self) -> Option<&SlowView> {
        self.slow.as_ref()
    }

    /// `slowPolicyView(policy)?.isSlow({ project, path }) ?? false`: with no `checks`, a file of
    /// a slow entry or one `slow.include` matches (`slowFiles`); with them, a file the default
    /// `slow` group owns.
    pub fn is_slow(&self, project: &str, path: &[u16]) -> bool {
        if self.slow.is_none() {
            return false;
        }
        if !self.checks() {
            return self.slow_projects.iter().any(|name| *name == project)
                || self.groups.marking().include.matches_units(path);
        }
        // No `checks` entry may take a default group's name, so the name is the default `slow`.
        self.group_of(project, path).name == SLOW_GROUP
    }

    /// `stopWaitBoundMs(policy)`.
    pub fn stop_wait_bound_ms(&self) -> f64 {
        self.stop_wait_bound_ms
    }

    /// `policy.slow.maxParallel`.
    pub fn slow_max_parallel(&self) -> f64 {
        get(&self.policy, "slow", "maxParallel")
            .and_then(number)
            .unwrap_or(4.0)
    }

    /// The runners that list a revision's test files (`listingRunnersField`): Vitest when
    /// `runsVitest`, then each listed kind but Jest.
    pub fn listing_runners(&self) -> &[Kind] {
        &self.listing_runners
    }

    /// `policy.baseline.onStart`.
    pub fn baseline_on_start(&self) -> &JsString {
        js_text(get(&self.policy, "baseline", "onStart")).expect("a settled policy's onStart")
    }

    /// `policy.runner.timeoutMs`; `None` when it is `null`.
    pub fn runner_timeout_ms(&self) -> Option<f64> {
        get(&self.policy, "runner", "timeoutMs").and_then(number)
    }

    /// `policy.slow.trigger`.
    pub fn slow_trigger(&self) -> &JsString {
        js_text(get(&self.policy, "slow", "trigger")).expect("a settled policy's slow.trigger")
    }

    /// `kindOfProject(policy, project)`.
    pub fn runner_kind(&self, project: &str) -> Kind {
        kind_of_project(&self.policy, project)
    }
}

/// `Math.max(0, Math.min(slowWaitMs, STOP_SLOW_WAIT_CAP_MS))`: `-0` gives `+0`, as `Math.max`.
fn stop_wait_bound(slow_wait_ms: Option<f64>) -> f64 {
    let x = slow_wait_ms.unwrap_or(120_000.0);
    let capped = if x < STOP_SLOW_WAIT_CAP_MS {
        x
    } else {
        STOP_SLOW_WAIT_CAP_MS
    };
    if capped > 0.0 { capped } else { 0.0 }
}
