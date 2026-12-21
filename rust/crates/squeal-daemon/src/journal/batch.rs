use super::{Journal, queue::Request, shared};
use crate::{
    inventory, ledger, results,
    writer::{Effect, Job, Priority},
};
use squeal_engine::{
    assembly::Write,
    outcomes::{Decision, Known},
};
use squeal_scheduler::Kind;
use squeal_store::repos::TestFileRef;
use std::{io, sync::Arc};

pub(super) struct Pending {
    pub incarnation: Arc<str>,
    pub token: u64,
    pub request: Request<Commit>,
}

#[derive(Default)]
pub(super) struct Commit {
    pub retained: Vec<(TestFileRef, Option<Known>)>,
    pub cursor: Option<ledger::Cursor>,
    pub growth: Option<inventory::Growth>,
    pub notifications: Vec<results::Notification>,
}

impl Journal {
    pub(super) fn capture(
        &self,
        token: u64,
        write: Write<'_>,
        at: i64,
        checkpoint: impl FnOnce(&super::WorktreeEngine) -> Option<String>,
    ) -> io::Result<Pending> {
        let engine = &self.engine;
        let id = engine.worktree().to_owned();
        let job = match write {
            Write::Revision(stage) => {
                let pass = ledger::Revision::capture(&self.cursor, &id, engine.ledger(), stage)
                    .map_err(io::Error::other)?;
                // A listing can move without a ledger delta, and a stat or HEAD
                // update need not advance the revision. Discovery may never finish.
                let revoke = engine.pending_pass_changed() || !pass.is_noop();
                // An unnumbered pass otherwise leaves status on the last revision's HEAD.
                // A restored ledger has no in-memory head. is_noop compares
                // the entire staged head with the durable cursor, including
                // unborn HEAD. Never turn that FIFO read into a write.
                let moved = (!pass.is_noop()
                    && stage.number().is_none()
                    && engine
                        .ledger()
                        .head()
                        .is_none_or(|last| last.head != stage.head().head))
                .then(|| {
                    squeal_json::to_string(&squeal_json::object! {
                        "head"=>stage.head().head.as_deref(), "dirty"=>stage.head().dirty,
                        "revision"=>engine.ledger().number()
                    })
                });
                let narrow = engine.pending_withdrawal();
                let stamp = self.stamp;
                let job = Job::journal(id.clone(), Priority::Ledger, move |tx, verified| {
                    let cursor = ledger::apply(tx, &pass)?;
                    if let Some(value) = &moved {
                        tx.execute(
                            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                            (format!("head-move.{id}"), value),
                        )?;
                    }
                    let effect = if !revoke {
                        Effect::Unchanged
                    } else if verified
                        && let Some(files) = &narrow
                        && inventory::stamp(tx)? == stamp
                    {
                        results::invalidate_files(tx, &id, files)?;
                        Effect::Files {
                            dirty: files.clone(),
                            inventory: None,
                        }
                    } else {
                        results::invalidate(tx, &id, None)?;
                        Effect::Unknown
                    };
                    Ok((
                        Commit {
                            cursor: Some(cursor),
                            ..Default::default()
                        },
                        effect,
                    ))
                });
                // Without a withdrawal or ledger delta, apply only checks the
                // cursor. Keep that read ordered with this root's other jobs.
                if revoke { job } else { job.deferred() }
            }
            Write::Inventory(_) => {
                let exact = ledger::Inventory::capture(
                    &self.cursor,
                    engine.ledger(),
                    engine.inventory_inputs()?,
                )
                .map_err(io::Error::other)?;
                let inherited = engine.pending_inherited().clone();
                let inventory = inventory::Inventory::capture(engine, at)?;
                let delta = inventory::Delta::capture(engine)?;
                let applied = self.stamp;
                let revision = engine.ledger().number();
                Job::journal(id.clone(), Priority::Reconcile, move |tx, verified| {
                    let (removed, mut dirty) = inventory.replace_tracked(tx)?;
                    let growth = shared::publish(tx, &id, &delta, Some(applied))?;
                    let retained = results::dormant::adopt(tx, &id, &inherited)?;
                    let stable = applied == growth.before && growth.before == growth.after;
                    let effect = if verified && stable && retained.is_empty() {
                        dirty.extend(inherited.keys().cloned());
                        results::reclassify_files(tx, &id, &removed, &dirty)?;
                        dirty.extend(removed);
                        Effect::Files {
                            dirty,
                            inventory: Some(revision),
                        }
                    } else {
                        results::reclassify(tx, &id, &removed)?;
                        Effect::Verified
                    };
                    let cursor = ledger::replace_exact(tx, &exact)?;
                    // Row 032-448: the same transaction lists this checked revision.
                    ledger::refined::applied(tx, &cursor)?;
                    Ok((
                        Commit {
                            retained,
                            cursor: Some(cursor),
                            growth: Some(growth),
                            ..Default::default()
                        },
                        effect,
                    ))
                })
            }
            Write::Results(batch) => {
                let claims: Vec<_> = batch
                    .files
                    .iter()
                    .filter(|_| self.scratch.is_live())
                    .map(|f| (f.file.clone(), f.key.clone()))
                    .collect();
                // 032-442: without claims (a Development scratch) no writer
                // marks this run `running`, so nothing else ends 394's
                // `queued` mark. Only a file this batch accepts settles it,
                // at that exact key, in this transaction. Live claims as before.
                let settled: Vec<_> = batch
                    .files
                    .iter()
                    .filter(|f| {
                        !self.scratch.is_live()
                            && f.decision == Decision::Accepted
                            && !f.key.is_empty()
                    })
                    .map(|f| (f.file.clone(), f.key.clone()))
                    .collect();
                let mut results = results::capture(engine)?;
                results.checkpoint_id = checkpoint(engine);
                let delta = inventory::Delta::capture(engine)?;
                let priority = if engine
                    .active_tier()
                    .is_some_and(|tier| tier.kind == Kind::Edit)
                {
                    Priority::Edit
                } else {
                    Priority::Ledger
                };
                let stamp = self.stamp;
                Job::journal(id.clone(), priority, move |tx, _| {
                    let mut dirty = results.touched();
                    if !claims.is_empty() {
                        let mut clear = tx.prepare(
                            "UPDATE test_file_keys SET pending=NULL WHERE worktree_id=?
                        AND project=? AND path=? AND key=? AND pending='running'",
                        )?;
                        let mut cleared = vec![];
                        for (f, key) in &claims {
                            if clear.execute((&id, &f.project, &f.path, key))? != 0 {
                                cleared.push(f.clone());
                            }
                        }
                        // A cancelled or lost selection can have no replacement
                        // states. Restore its prior classification as well.

                        let touched: std::collections::HashSet<_> = dirty.iter().collect();
                        cleared.retain(|f| !touched.contains(f));
                        if !cleared.is_empty() {
                            results::reclassify_files(tx, &id, &[], &cleared)?;
                            dirty.extend(cleared);
                        }
                    }
                    let notifications = results::apply(tx, &results)?;
                    // After `apply`, which classifies a result accepted at the
                    // row's own key `current` with or without the mark. The
                    // mark stays `queued` up to this run's own commit.
                    if !settled.is_empty() {
                        let mut owed = tx.prepare(
                            "UPDATE test_file_keys SET pending=NULL WHERE worktree_id=?
                        AND project=? AND path=? AND key=? AND pending='queued'",
                        )?;
                        for (f, key) in &settled {
                            owed.execute((&id, &f.project, &f.path, key))?;
                        }
                    }
                    let growth = shared::publish(tx, &id, &delta, None)?;
                    let effect = if growth.before == stamp && growth.before == growth.after {
                        Effect::Files {
                            dirty,
                            inventory: None,
                        }
                    } else {
                        Effect::Unknown
                    };
                    Ok((
                        Commit {
                            notifications,
                            growth: Some(growth),
                            ..Default::default()
                        },
                        effect,
                    ))
                })
                .result_commit(&self.first_result)
            }
        };
        Ok(Pending {
            incarnation: self.incarnation.clone(),
            token,
            request: Request::new(job),
        })
    }
}
