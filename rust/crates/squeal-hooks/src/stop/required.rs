use super::{Daemon, View};
use squeal_json::JsString;
use squeal_keys::volatile::TempRoots;
use std::collections::HashSet;

/// For a live current failure, compare the same check in this consumer's view, not its
/// former file key or a transition id. Outer None means absent or a non-failure.
pub fn untold(
    roots: &TempRoots,
    current: Option<&JsString>,
    prior_fail: Option<Option<&JsString>>,
) -> bool {
    match prior_fail {
        None => true,
        Some(old) if old == current => false,
        Some(Some(old)) if let Some(new) = current => {
            roots.renormalize_fingerprint(old) != roots.renormalize_fingerprint(new)
        }
        _ => true,
    }
}

/// Ordered projections of one read. Per-file lists name the owning group once per file.
/// Tests and lint contain only stopRequires groups, lint only for enabled tools.
#[derive(Default)]
pub struct Required<'a> {
    pub tests: &'a [&'a str],
    pub lint: &'a [&'a str],
    pub open_tests: &'a [&'a str],
    pub open_lint: &'a [&'a str],
    pub refining: bool,
    pub untold_tests: &'a [&'a str],
    pub untold_lint: &'a [&'a str],
    pub blocking_lint: bool,
    pub max_holds: u64,
    pub group_texts: bool,
}

#[derive(Debug, PartialEq)]
pub enum Cause<'a> {
    Open {
        tests: Vec<&'a str>,
        refining: bool,
        lint: Vec<&'a str>,
    },
    Failed {
        tests: Vec<&'a str>,
        lint: Vec<&'a str>,
        blocking_lint: bool,
    },
}

/// Groups in advice order. A last hold adds every group's run command, even for failures.
#[derive(Debug, PartialEq)]
pub struct Hold<'a> {
    pub cause: Cause<'a>,
    pub groups: Vec<&'a str>,
    pub last: bool,
    pub revision: u64,
    pub waited_ms: Option<f64>,
}

/// Display only. The default group's spelling differs from a configured group's.
pub fn run_command(command: &JsString, group: &str) -> JsString {
    let mut result = command.clone();
    result.push_str(" run ");
    result.push_str(if group == "slow" { "--slow" } else { group });
    result.push_str(" --wait");
    result
}

fn distinct<'a>(groups: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut seen = HashSet::new();
    groups.filter(|&g| seen.insert(g)).collect()
}

impl<'a> Required<'a> {
    pub fn enabled(&self) -> bool {
        !self.tests.is_empty() || !self.lint.is_empty()
    }

    pub(super) fn available(&self, holds: u64) -> bool {
        self.enabled() && holds < self.max_holds.max(1)
    }

    fn tests_in(&self, groups: &'a [&'a str]) -> Vec<&'a str> {
        distinct(groups.iter().copied().filter(|g| self.tests.contains(g)))
    }

    fn lint_in(&self, groups: &'a [&'a str]) -> Vec<&'a str> {
        distinct(groups.iter().copied().filter(|g| self.lint.contains(g)))
    }

    pub(super) fn open(&self) -> bool {
        (self.refining && !self.tests.is_empty()) || self.requests().next().is_some()
    }

    pub(super) fn requests(&self) -> impl Iterator<Item = &'a str> {
        self.open_tests
            .iter()
            .filter(|g| self.tests.contains(g))
            .chain(self.open_lint.iter().filter(|g| self.lint.contains(g)))
            .copied()
    }

    /// Both entries use open-before-failing. A requested stop excuses only the open work.
    pub(super) fn hold(
        &self,
        view: &View<'_>,
        main: bool,
        waited_ms: Option<f64>,
    ) -> Option<Hold<'a>> {
        if !self.enabled() || view.unchanged() || (main && !self.available(view.holds)) {
            return None;
        }
        let (cause, groups) = if view.daemon != Daemon::StoppedByRequest && self.open() {
            let mut tests = self.tests_in(self.open_tests);
            let refining = self.refining && !self.tests.is_empty();
            if refining && tests.is_empty() {
                tests.extend_from_slice(self.tests);
            }
            let lint = self.lint_in(self.open_lint);
            let groups = distinct(tests.iter().chain(&lint).copied());
            (
                Cause::Open {
                    tests,
                    refining,
                    lint,
                },
                groups,
            )
        } else {
            // Fast news already includes untold failures. Only blocking lint holds there.
            let (tests, lint) = if waited_ms.is_some() {
                (
                    self.tests_in(self.untold_tests),
                    self.lint_in(self.untold_lint),
                )
            } else {
                (vec![], vec![])
            };
            let blocking_lint = self.blocking_lint && !self.lint.is_empty();
            let names = if blocking_lint { self.lint } else { &lint };
            let groups = distinct(tests.iter().chain(names).copied());
            (
                Cause::Failed {
                    tests,
                    lint,
                    blocking_lint,
                },
                groups,
            )
        };
        (!groups.is_empty()).then_some(Hold {
            cause,
            groups,
            waited_ms,
            revision: view.revision,
            last: main && self.group_texts && view.holds + 1 >= self.max_holds,
        })
    }
}

impl Hold<'_> {
    /// Per open group; also the command list of a last-hold line. Failures alone have no
    /// run advice before the last hold. Lint blocking has its own `lint --changed` remedy.
    pub fn commands(&self, command: &JsString) -> Vec<JsString> {
        if !self.last && matches!(self.cause, Cause::Failed { .. }) {
            return vec![];
        }
        self.groups
            .iter()
            .map(|g| run_command(command, g))
            .collect()
    }

    /// For the waited open-test line only. Supply pending test-file counts in `after` order.
    pub fn pending_before<'a>(
        &self,
        group: &str,
        required: &Required<'_>,
        running: bool,
        after: &[(&'a str, u64)],
    ) -> Vec<(&'a str, u64)> {
        if let Cause::Open { tests, .. } = &self.cause
            && tests.contains(&group)
            && self.waited_ms.is_some()
            && required.group_texts
            && required.open_tests.contains(&group)
            && !running
        {
            return after
                .iter()
                .copied()
                .filter(|(_, count)| *count > 0)
                .collect();
        }
        vec![]
    }
}
