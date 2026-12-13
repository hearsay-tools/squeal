//! Independent decision probes, not delivery. Never retain or apply a side patch.
use super::*;
use crate::{
    scratch::Scratch,
    surfaces::{self, Alongside, Boundary, Read, StopEvidence, Target},
};
use std::io;

#[derive(PartialEq)]
pub struct LintFile<'a> {
    pub group: &'a str,
    pub tool: String,
    pub path: String,
}

#[derive(Default, PartialEq)]
pub struct SideFacts<'a> {
    pub open: Vec<LintFile<'a>>,
    pub untold: Vec<LintFile<'a>>,
    pub code_reason: Option<String>,
    pub required_reason: Option<String>,
    pub other_reason: Option<String>,
    pub lint_error: Option<io::ErrorKind>,
    pub code_error: Option<io::ErrorKind>,
    pub(super) open_groups: Vec<&'a str>,
    pub(super) untold_groups: Vec<&'a str>,
    // Compare the entire decision evidence, including changes behind a display cap.
    blocking: Vec<(String, String, Option<usize>, i64)>,
    untold_at: Vec<(Option<usize>, i64)>,
    lint_prior: Option<String>,
    probed: bool,
}

impl<'a> SideFacts<'a> {
    fn collect_open(&mut self, policy: &'a Policy) -> impl FnMut(&str, &str) -> Result<()> {
        let mut remaining = 1usize << 20;
        move |path, tool| {
            if let Some(group) = policy.lint_group(tool) {
                remaining = remaining
                    .checked_sub(tool.len() + path.len())
                    .ok_or(Error::InvalidQuery)?;
                if self.open.len() == 16_384 {
                    return Err(Error::InvalidQuery);
                }
                self.open.push(LintFile {
                    group,
                    tool: tool.into(),
                    path: path.into(),
                });
            }
            Ok(())
        }
    }
    fn lint(&mut self, policy: &'a Policy, command: &str, lint: surfaces::Lint) {
        self.lint_prior = lint.patch.as_ref().map(|p| p.prior_mark().to_owned());
        self.open_groups = self.open.iter().map(|f| f.group).collect();
        self.required_reason =
            lint.blocking_reason(command, |tool| policy.lint_group(tool).is_some());
        self.other_reason = lint.blocking_reason(command, |tool| policy.lint_group(tool).is_none());
        for c in &lint.untold {
            if let Some(group) = policy.lint_group(&c.tool) {
                self.untold_groups.push(group);
                self.untold_at.push((c.findings, c.revision));
                self.untold.push(LintFile {
                    group,
                    tool: c.tool.clone(),
                    path: c.path.clone(),
                });
            }
        }
        self.blocking = lint
            .blocking
            .into_iter()
            .map(|c| (c.tool, c.path, c.findings, c.revision))
            .collect();
    }
}
impl<'a> Facts<'a> {
    fn probe(&self, s: &Scratch, at: i64, command: &str) -> SideFacts<'a> {
        let policy = self.policy;
        let pin = &self.guard.pin;
        let target = Target {
            consumer: pin.key().identity().clone(),
            generation: pin.generation().clone(),
        };
        let read = Read {
            target: &target,
            at,
            since: self.code_bound(),
            command,
            blocking: policy.lint_blocking,
            boundary: Boundary::Stop { ride: false },
        };
        let mut result = SideFacts {
            probed: true,
            ..Default::default()
        };
        if policy.lint_blocking || !policy.lint_groups.is_empty() {
            let lint = surfaces::prepare_lint(s, read).and_then(|lint| {
                if !policy.lint_groups.is_empty() {
                    surfaces::open_files(s, &policy.worktree, result.collect_open(policy))?;
                }
                result.lint(policy, command, lint);
                Ok(())
            });
            if let Err(e) = lint {
                result.open.clear();
                result.lint_error = Some(e.kind());
            }
        }
        if let Some(code) = policy.code {
            match surfaces::prepare_code(
                s,
                Read {
                    blocking: true,
                    ..read
                },
                code,
                Alongside::default(),
            ) {
                Ok(evidence) => result.code_reason = evidence.blocking,
                Err(e) => result.code_error = Some(e.kind()),
            }
        }
        result
    }
    /// Call after releasing main SQL. Missing evidence is not a clean side.
    pub fn probe_sides(&mut self, s: &Scratch, at: i64, command: &str) {
        self.set_sides(self.probe(s, at, command));
    }
    /// Inside the first Main job, on its actual just-opened generation. No I/O.
    pub fn attach_sides(&mut self, evidence: &StopEvidence) -> Result<()> {
        let pin = &self.guard.pin;
        if pin.key() != &evidence.key || pin.registered_at() != evidence.at {
            return Err(Error::InvalidQuery);
        }
        let policy = self.policy;
        let mut result = SideFacts {
            probed: true,
            ..Default::default()
        };
        if policy.lint_blocking || !policy.lint_groups.is_empty() {
            let (open, lint) = evidence.lint(self.code_bound(), policy.lint_blocking)?;
            {
                let mut visit = result.collect_open(policy);
                for (path, tool) in open {
                    visit(path, tool)?;
                }
            }
            result.lint(policy, &evidence.command, lint);
        }
        if let Some(code) = policy.code {
            result.code_reason = evidence.code_reason(self.code_bound(), code)?;
        }
        self.set_sides(result);
        Ok(())
    }
    fn set_sides(&mut self, sides: SideFacts<'a>) {
        self.sides = sides;
        self.fast.newly_over = self.sides.code_reason.is_some();
        self.fast.other_lint_failure = self.sides.other_reason.is_some();
    }
    /// Before decision, outside SQL. No cross-store atomicity or admission fence.
    pub fn recheck_sides(&self, s: &Scratch, at: i64, command: &str) -> io::Result<bool> {
        let now = self.probe(s, at, command);
        if let Some(kind) = self
            .sides
            .lint_error
            .or(self.sides.code_error)
            .or(now.lint_error)
            .or(now.code_error)
        {
            return Err(kind.into());
        }
        Ok(now == self.sides)
    }
}
