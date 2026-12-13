//! The live projection is independent of the SQL witness. Never construct it from the store.
use super::{Facts, Guard, Selection};
use crate::consumers::Pin;
use rusqlite::{Result, Transaction};
use squeal_hooks::before::{
    Consumer, Decision, FileEvidence, Listing, Live, Observed, Outcome, Peek,
};
use squeal_json::{JsString, Object};
use squeal_scheduler::Phase;
use squeal_text::{check::CheckId, views::TestFileRef};
use std::{path::Path, time::Instant};

/// One row per live file, in SQLite project/path order. `current` includes closure and known-key verification.
#[derive(Clone, Copy, PartialEq)]
pub struct Row<'a> {
    pub file: &'a TestFileRef,
    pub key: Option<&'a str>,
    pub current: bool,
    pub phase: Option<Phase>,
    pub run_id: Option<&'a str>,
    pub checks: &'a [(CheckId, Outcome)],
}

/// Projection of a pinned owner after nonquiet refresh and final peer check. Never a last status.
#[derive(Clone, Copy, PartialEq)]
pub struct View<'a> {
    pub root: &'a Path,
    pub registration: &'a str,
    pub revision: i64,
    pub policy: &'a Object,
    pub growth: Option<u64>,
    pub fresh: bool,
    pub listed: bool,
    pub complete: bool,
    pub refined: bool,
    pub installed: bool,
    pub omitted: Option<usize>,
    pub rows: &'a [Row<'a>],
}

/// Snapshot read. No output authority. Release the transaction before `confirm`.
pub struct Proposal<'a> {
    selection: &'a Selection<'a>,
    view: View<'a>,
    guard: Guard,
}
/// Use the reason only after a successful immediate CAS. Never retry a lost reply.
pub struct Denial {
    pub revision: i64,
    pub resume: bool,
    pub reason: JsString,
    pub guard: Guard,
}

impl Selection<'_> {
    pub fn prepare<'a>(
        &'a self,
        tx: &Transaction<'_>,
        pin: &Pin,
        view: &View<'a>,
    ) -> Result<Option<Proposal<'a>>> {
        if !(view.fresh && view.listed && view.complete && view.refined && view.installed)
            || view.registration.is_empty()
            || view.root.as_os_str() != self.source.env.root().as_os_str()
            || self.source.facts.policy.as_object() != Some(view.policy)
            || self.omitted != view.omitted
            || self.files.len() != view.rows.len()
            || !self.files.iter().eq(view.rows.iter().map(|r| r.file))
            // Multi-file reasons follow the store's binary TEXT order, not engine ids.
            || self.files.windows(2).any(|pair| {
                let [a, b] = [&pair[0], &pair[1]];
                (a.project.as_str(), a.path.as_str()) > (b.project.as_str(), b.path.as_str())
            })
            || view
                .rows
                .iter()
                .map(|r| r.key.map_or(0, str::len))
                .sum::<usize>()
                > 1024 * 1024
            || self.selected.iter().any(|&i| {
                let row = &view.rows[i];
                !row.current
                    || row.phase != Some(Phase::Settled)
                    || row.key.is_none()
                    || row.checks.is_empty()
            })
        {
            return Ok(None);
        }
        let Some(guard) = Guard::capture(tx, pin, self, view)? else {
            return Ok(None);
        };
        if self
            .selected
            .iter()
            .zip(guard.states())
            .any(|(&i, s)| view.rows[i].checks.len() != s.len())
        {
            return Ok(None);
        }
        Ok(Some(Proposal {
            selection: self,
            view: *view,
            guard,
        }))
    }
}

impl Proposal<'_> {
    /// After rechecking the live owner, outside SQL and map locks, immediately before submission.
    pub fn confirm(self, now: &View<'_>) -> Option<Denial> {
        let s = self.selection;
        let source = s.source;
        if Instant::now() >= s.end
            || &self.view != now
            || now.root.as_os_str() != source.env.root().as_os_str()
        {
            return None;
        }
        let facts = Facts::read(source.env, source.session, source.event)?;
        if facts != source.facts || !s.matching.current(source.env) {
            return None;
        }
        let engine: Vec<Vec<_>> = s
            .selected
            .iter()
            .map(|&i| {
                now.rows[i]
                    .checks
                    .iter()
                    .map(|(check, outcome)| Observed {
                        check,
                        outcome: *outcome,
                    })
                    .collect()
            })
            .collect();
        let states: Vec<Vec<_>> = self
            .guard
            .states()
            .iter()
            .map(|rows| rows.iter().map(|row| row.state()).collect())
            .collect();
        let mut evidence: Vec<_> = now
            .rows
            .iter()
            .map(|_| FileEvidence {
                key: None,
                engine_key: None,
                pending: true,
                engine: &[],
                states: &[],
            })
            .collect();
        for (n, &i) in s.selected.iter().enumerate() {
            let row = &now.rows[i];
            evidence[i] = FileEvidence {
                key: self.guard.key(n),
                engine_key: row.key,
                pending: false,
                engine: &engine[n],
                states: &states[n],
            };
        }
        let decision = facts.plan(source.harness, source.event, |plan, resolved| {
            let live = Live {
                revision: now.revision,
                alive: true,
                fresh: now.fresh,
                listed: now.listed,
                complete: now.complete,
                refined: now.refined,
                installed: now.installed,
                deny_when_current: facts.policy["testCommand"]["denyWhenCurrent"].as_bool()?,
                resolved,
                listing: Listing {
                    files: s.files,
                    configured: &source.configured(),
                    omitted: now.omitted,
                    vitest_excludes: !facts.policy["vitest"]["exclude"].as_array()?.is_empty(),
                    matching: &s.matching,
                },
                evidence: &evidence,
            };
            Some(plan.decide(Consumer::Available, Peek::Unavailable, Some(&live)))
        })?;
        let Decision::Spend {
            resume,
            revision,
            reason,
            selected,
        } = decision
        else {
            return None;
        };
        if selected != s.selected || Instant::now() >= s.end {
            return None;
        }
        Some(Denial {
            resume,
            revision,
            reason,
            guard: self.guard,
        })
    }
}
