//! The live projection is independent of the SQL witness. Never construct it from the store.
use super::{Facts, Guard, Selection};
use crate::consumers::Pin;
use crate::registration::evidence::{Evidence, File};
use rusqlite::{Result, Transaction};
use squeal_engine::outcomes::{Check, Outcome};
use squeal_hooks::before::{Consumer, Decision, FileEvidence, Listing, Live, Observed, Peek};
use squeal_hooks::{before, header::Header};
use squeal_json::JsString;
use squeal_scheduler::Phase;
use squeal_text::{check::CheckId, views::TestFileRef};
use std::time::Instant;

/// Snapshot read. No output authority. Release the transaction before `confirm`.
pub struct Proposal<'a> {
    selection: &'a Selection<'a>,
    view: &'a Evidence,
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
        view: &'a Evidence,
        header: &Header,
    ) -> Result<Option<Proposal<'a>>> {
        let complete =
            view.fresh && view.ready && !view.quiet && !view.refining && view.omitted.is_some();
        if !complete || !header.listed || header.pending || header.awaiting
            || view.registration.is_empty()
            || view.worktree != pin.key().identity().worktree_id
            || self.source.facts.policy.as_object() != Some(view.policy())
            || self.omitted != view.omitted
            || self.filters_from != view.filters_from
            || self.files.len() != view.files.len()
            || self.files.iter().zip(&view.files).any(|(name, f)| {
                name.project.as_str() != Some(&f.project) || name.path.as_str() != Some(&f.path)
            })
            // Multi-file reasons follow the store's binary TEXT order, not engine ids.
            || self.files.windows(2).any(|pair| {
                let [a, b] = [&pair[0], &pair[1]];
                (a.project.as_str(), a.path.as_str()) > (b.project.as_str(), b.path.as_str())
            })
            || view
                .files
                .iter()
                .map(|r| r.verified_key().map_or(0, str::len))
                .sum::<usize>()
                > 1024 * 1024
            // By an open import list a file has no current result yet (032-1425).
            || self.selected.iter().any(|i| view.open.binary_search(i).is_ok())
            || self.selected.iter().any(|&i| {
                let row = &view.files[i];
                !row.current
                    || row.phase != Some(Phase::Settled)
                    || row.verified_key().is_none()
                    || row.known.as_ref().is_none_or(|k| {
                        k.checks.is_empty() || k.key.as_ref() != Some(&row.key)
                    })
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
            .any(|(&i, s)| view.files[i].known.as_ref().unwrap().checks.len() != s.len())
        {
            return Ok(None);
        }
        Ok(Some(Proposal {
            selection: self,
            view,
            guard,
        }))
    }
}

impl Proposal<'_> {
    /// After rechecking the live owner, outside SQL and map locks, immediately before submission.
    pub fn confirm(self, now: &Evidence) -> Option<Denial> {
        let s = self.selection;
        let source = s.source;
        if Instant::now() >= s.end || (!std::ptr::eq(self.view, now) && self.view != now) {
            return None;
        }
        let facts = Facts::read(source.env, source.session, source.event)?;
        if facts != source.facts || !s.matching.current(source.env) {
            return None;
        }
        let mut left = 1024 * 1024;
        let checks = s
            .selected
            .iter()
            .map(|&i| observed(&now.files[i], &s.files[i], &mut left))
            .collect::<Option<Vec<_>>>()?;
        let engine: Vec<Vec<_>> = checks
            .iter()
            .map(|rows| {
                rows.iter()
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
            .files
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
            let row = &now.files[i];
            evidence[i] = FileEvidence {
                key: self.guard.key(n),
                engine_key: row.verified_key(),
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
                listed: true,
                complete: true,
                refined: true,
                installed: true,
                deny_when_current: facts.policy["testCommand"]["denyWhenCurrent"].as_bool()?,
                resolved,
                listing: Listing {
                    files: s.files,
                    configured: &source.configured(),
                    omitted: now.omitted,
                    vitest_excludes: !facts.policy["vitest"]["exclude"].as_array()?.is_empty(),
                    filters_from: &now.filters_from,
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

fn observed(
    f: &File,
    file: &TestFileRef,
    left: &mut usize,
) -> Option<Vec<(CheckId, before::Outcome)>> {
    let mut checks = Vec::new();
    for row in &f.known.as_ref()?.checks {
        *left = left.checked_sub(f.project.len() + f.path.len())?;
        let project = file.project.clone();
        let test_path = file.path.clone();
        let check = match &row.check {
            Check::Setup => return None,
            Check::File => CheckId::File { project, test_path },
            Check::Test(n) => CheckId::Test {
                project,
                test_path,
                full_name: n.clone(),
            },
        };
        let outcome = match row.outcome {
            Outcome::Pass => before::Outcome::Pass,
            Outcome::Fail => before::Outcome::Fail,
            Outcome::Skip => before::Outcome::Skip,
            Outcome::Unknown => before::Outcome::Unknown,
        };
        checks.push((check, outcome));
    }
    Some(checks)
}
