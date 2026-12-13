use super::{Journal, queue::Request};
use crate::{
    inventory, ledger, results,
    writer::{Job, Priority},
};
use squeal_engine::assembly::Write;
use squeal_scheduler::Kind;
use std::{io, sync::Arc};

pub(super) struct Pending {
    pub incarnation: Arc<str>,
    pub token: u64,
    pub request: Request<Commit>,
}

#[derive(Default)]
pub(super) struct Commit {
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
                Job::new(id, Priority::Ledger, move |tx| {
                    Ok(Commit {
                        cursor: Some(ledger::apply(tx, &pass)?),
                        ..Default::default()
                    })
                })
            }
            Write::Inventory(_) => {
                let exact = ledger::Inventory::capture(
                    &self.cursor,
                    engine.ledger(),
                    engine.inventory_inputs()?,
                )
                .map_err(io::Error::other)?;
                let inventory = inventory::Inventory::capture(engine, at)?;
                let delta = inventory::Delta::capture(engine)?;
                Job::new(id.clone(), Priority::Reconcile, move |tx| {
                    let removed = inventory.replace(tx)?;
                    results::reclassify(tx, &id, &removed)?;
                    Ok(Commit {
                        cursor: Some(ledger::replace_exact(tx, &exact)?),
                        growth: Some(delta.merge(tx)?),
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
                Job::new(id, priority, move |tx| {
                    Ok(Commit {
                        notifications: results::apply(tx, &results)?,
                        growth: Some(delta.merge(tx)?),
                        ..Default::default()
                    })
                })
            }
        };
        Ok(Pending {
            incarnation: self.incarnation.clone(),
            token,
            request: Request::new(job),
        })
    }
}
