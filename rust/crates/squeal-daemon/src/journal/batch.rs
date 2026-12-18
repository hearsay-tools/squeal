use super::{Journal, queue::Request, shared};
use crate::{
    inventory, ledger, results,
    writer::{Job, Priority},
};
use squeal_engine::{assembly::Write, outcomes::Known};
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
    pub(super) fn capture(&self, token: u64, write: Write<'_>, at: i64) -> io::Result<Pending> {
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
                let job = Job::new(id.clone(), Priority::Ledger, move |tx| {
                    let cursor = ledger::apply(tx, &pass)?;
                    if let Some(value) = &moved {
                        tx.execute(
                            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                            (format!("head-move.{id}"), value),
                        )?;
                    }
                    if revoke {
                        results::invalidate(tx, &id, None)?;
                    }
                    Ok(Commit {
                        cursor: Some(cursor),
                        ..Default::default()
                    })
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
                Job::new(id.clone(), Priority::Reconcile, move |tx| {
                    let removed = inventory.replace(tx)?;
                    let growth = shared::publish(tx, &id, &delta, Some(applied))?;
                    let retained = results::dormant::adopt(tx, &id, &inherited)?;
                    results::reclassify(tx, &id, &removed)?;
                    Ok(Commit {
                        retained,
                        cursor: Some(ledger::replace_exact(tx, &exact)?),
                        growth: Some(growth),
                        ..Default::default()
                    })
                })
            }
            Write::Results(_) => {
                let results = results::capture(engine)?;
                let delta = inventory::Delta::capture(engine)?;
                let priority = if engine
                    .active_tier()
                    .is_some_and(|tier| tier.kind == Kind::Edit)
                {
                    Priority::Edit
                } else {
                    Priority::Ledger
                };
                Job::new(id.clone(), priority, move |tx| {
                    Ok(Commit {
                        notifications: results::apply(tx, &results)?,
                        growth: Some(shared::publish(tx, &id, &delta, None)?),
                        ..Default::default()
                    })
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
