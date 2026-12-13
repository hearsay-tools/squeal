//! Independent decision probes, not delivery. Never retain or apply a side patch.
use super::*;
use crate::{
    scratch::Scratch,
    surfaces::{self, Alongside, Boundary, Read, Target},
    writer,
};
use squeal_store::StoreKind;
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

fn open<'a>(s: &Scratch, policy: &'a Policy) -> io::Result<Vec<LintFile<'a>>> {
    writer::snapshot(s, StoreKind::Lint, |tx| {
        let mut q = tx.prepare(
            "SELECT c.path,c.tool FROM states s LEFT JOIN checks c ON c.id=s.check_id
            WHERE s.worktree_id=? AND (s.stale=1 OR s.outcome='pending') ORDER BY c.path,c.tool",
        )?;
        let mut rows = q.query([&policy.worktree])?;
        let mut result = vec![];
        let mut remaining = 1usize << 20;
        while let Some(row) = rows.next()? {
            let tool = row.get_ref(1)?.as_str()?;
            if let Some(group) = policy.lint_group(tool) {
                let path = row.get_ref(0)?.as_str()?;
                remaining = remaining
                    .checked_sub(tool.len() + path.len())
                    .ok_or(Error::InvalidQuery)?;
                if result.len() == 16384 {
                    return Err(Error::InvalidQuery);
                }
                result.push(LintFile {
                    group,
                    tool: tool.into(),
                    path: path.into(),
                });
            }
        }
        Ok(result)
    })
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
                    result.open = open(s, policy)?;
                }
                Ok(lint)
            });
            match lint {
                Ok(lint) => {
                    result.lint_prior = lint.patch.as_ref().map(|p| p.prior_mark().to_owned());
                    result.open_groups = result.open.iter().map(|f| f.group).collect();
                    result.required_reason =
                        lint.blocking_reason(command, |tool| policy.lint_group(tool).is_some());
                    result.other_reason =
                        lint.blocking_reason(command, |tool| policy.lint_group(tool).is_none());
                    for c in &lint.untold {
                        if let Some(group) = policy.lint_group(&c.tool) {
                            result.untold_groups.push(group);
                            result.untold_at.push((c.findings, c.revision));
                            result.untold.push(LintFile {
                                group,
                                tool: c.tool.clone(),
                                path: c.path.clone(),
                            });
                        }
                    }
                    result.blocking = lint
                        .blocking
                        .into_iter()
                        .map(|c| (c.tool, c.path, c.findings, c.revision))
                        .collect();
                }
                Err(e) => result.lint_error = Some(e.kind()),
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
        self.sides = self.probe(s, at, command);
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
