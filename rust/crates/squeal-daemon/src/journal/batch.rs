use super::{Journal, queue::Request, shared};
use crate::{
    inventory::{self, parts::PART, sweep::Sweep},
    ledger,
    results::{self, Files},
    writer::{Before, Effect, Job, Priority},
};
use rusqlite::Transaction;
use squeal_engine::{
    assembly::{RunArchive, Write},
    outcomes::{Decision, Known},
};
use squeal_scheduler::Kind;
use squeal_store::repos::TestFileRef;
use std::{io, sync::Arc, time::Instant};

pub(super) struct Pending {
    pub incarnation: Arc<str>,
    pub token: u64,
    pub request: Request<Commit>,
    pub archive: Option<RunArchive>,
    /// How to go on after a part of an inventory.
    pub parts: Option<Arc<Parts>>,
}
/// The transaction for the part from this file on, or `None` for the last.
pub(super) type Parts = dyn Fn(Option<usize>) -> Job<Commit> + Send + Sync;

#[derive(Default)]
pub(super) struct Commit {
    /// Not the last part. The value goes to `Parts`.
    pub part: Option<Option<usize>>,
    pub sweep: Option<Sweep>,
    pub retained: Vec<(TestFileRef, Option<Known>)>,
    pub cursor: Option<ledger::Cursor>,
    pub awaiting_install: Option<bool>,
    pub growth: Option<inventory::Growth>,
    pub notifications: Vec<results::Notification>,
    /// Every input was compared with the disk for the first time.
    pub looked: bool,
    /// New failures to look at again, by the key they failed at.
    pub looks: Vec<(TestFileRef, String)>,
    /// What `Write::Kept` did not write.
    pub left: Option<super::kept::Left>,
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
        let mut archive = None;
        let mut parts = None;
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
                let revision = stage.number().unwrap_or(engine.ledger().number());
                let missing = engine.missing_install().cloned();
                // The first install check always reports a change. With packages
                // present, only a wait left by the previous owner needs a write.
                let changed =
                    engine.install_changed() && (missing.is_some() || self.awaiting_install);
                let narrow = engine.pending_revocation();
                // Of a machine, only its next listing confirms the rest.
                let asked = (stage.number().zip(narrow.as_ref()))
                    .and_then(|(n, _)| ledger::refined::asks(n, &engine.projects_on_a_machine()));
                let stamp = self.stamp;
                // What it withdraws is no longer called current. Else each file
                // must be as it was, or the first listing is the look.
                let looked = self.unlooked && (revoke || engine.unlisted_stand());
                let first = looked.then(|| self.incarnation.clone());
                let job = Job::journal(id.clone(), Priority::Ledger, move |tx, verified| {
                    let cursor = ledger::apply(tx, &pass)?;
                    if changed {
                        super::install::record(tx, &id, missing.as_ref(), revision, at)?;
                    }
                    if let Some(owner) = &first {
                        ledger::unlooked::looked(tx, &id, owner)?;
                    }
                    if let Some(value) = &moved {
                        tx.execute(
                            "INSERT OR REPLACE INTO meta(key,value) VALUES (?,?)",
                            (format!("head-move.{id}"), value),
                        )?;
                    }
                    let effect = if !revoke {
                        Effect::Unchanged
                    } else if verified
                        && let Some((files, still_absent)) = &narrow
                        && inventory::stamp(tx)? == stamp
                        && still_absent()
                    {
                        results::invalidate_files(tx, &id, files)?;
                        if let Some(asked) = &asked {
                            ledger::refined::asked(tx, &id, asked)?;
                        }
                        Effect::Files {
                            dirty: files.clone(),
                            inventory: None,
                        }
                    } else {
                        results::invalidate(tx, &id, None)?;
                        Effect::Worktree
                    };
                    if missing.is_some() && revoke {
                        tx.execute("UPDATE main.test_file_keys SET pending=NULL WHERE worktree_id=? AND pending IS NOT NULL", [&id])?;
                        let before = ledger::refined::applied(tx, &cursor)?;
                        ledger::unanswered::note(tx, &cursor, before, true)?;
                    }
                    Ok((
                        Commit {
                            cursor: Some(cursor),
                            awaiting_install: changed.then_some(missing.is_some()),
                            looked,
                            ..Default::default()
                        },
                        effect,
                    ))
                });
                // Without a withdrawal, ledger delta or first look, apply only
                // checks the cursor. Keep that read ordered with this root's other jobs.
                if revoke || looked || changed {
                    job
                } else {
                    job.deferred()
                }
            }
            Write::Inventory(_) => {
                let exact = ledger::Inventory::capture(
                    &self.cursor,
                    engine.ledger(),
                    engine.inventory_inputs()?,
                )
                .map_err(io::Error::other)?;
                let inherited = engine.pending_inherited().clone();
                let payable = inherited
                    .iter()
                    .filter(|(file, k)| engine.can_pay_with_retained(file, k))
                    .map(|(file, _)| file.clone())
                    .collect();
                let tentative = engine.tentative_inventory();
                let inventory = Arc::new(inventory::Inventory::capture_after(
                    engine,
                    at,
                    &mut self.made.borrow_mut(),
                )?);
                let delta = inventory::Delta::capture(engine)?;
                let (shared, root) = (inventory.clone(), id.clone());
                let applied = self.stamp;
                let origin = self.origin.clone();
                let revision = engine.ledger().number();
                let partial = engine.partial_inventory();
                let installs = engine.inventory_installs()?;
                let folders = engine.inventory_folders()?;
                let unfinished = engine.has_unfinished_work();
                let first = (self.unlooked && !partial).then(|| self.incarnation.clone());
                let last = Arc::new(move |tx: &Transaction<'_>, proof: Before, end: Instant| {
                    let (removed, mut dirty) = inventory.replace_tracked(tx)?;
                    let mut publication = shared::Publication {
                        stamp: applied,
                        history: proof.history.filter(|h| Arc::ptr_eq(&origin, &h.origin)),
                        missed: Some(vec![]),
                    };
                    let (growth, taken, step) =
                        shared::publish(tx, &id, &delta, Some(&mut publication))?;
                    let ((retained, notifications), proven) = results::dormant::take_over(
                        tx,
                        &id,
                        &inherited,
                        (revision, at),
                        tentative,
                        &payable,
                    )?;
                    // A state only follows its file's key, demand and result. These
                    // keys name all that this worktree knew, also what its own run
                    // just added, so only the rows that moved can have a new state.
                    // After a growth it did not know, `publish` took keys again.
                    let known = applied == growth.before;
                    let effect = if proof.verified
                        && retained.is_empty()
                        && let Some(missed) = publication.missed
                    {
                        if !missed.is_empty() {
                            dirty.extend(missed);
                            dirty.sort_unstable_by(|a, b| {
                                (&a.project, &a.path).cmp(&(&b.project, &b.path))
                            });
                            dirty.dedup();
                        }
                        dirty.extend(inherited.keys().cloned());
                        let files = Files::Changed(&dirty);
                        results::reclassify_beside(tx, &id, &removed, files, &proven)?;
                        dirty.extend(removed);
                        if partial {
                            // Its rows alone have the new revision (032-1235).
                            dirty.extend(inventory.listed().cloned());
                        }
                        if partial && dirty.is_empty() {
                            Effect::Verified
                        } else {
                            Effect::Files {
                                dirty,
                                inventory: (!partial).then_some(revision),
                            }
                        }
                    } else if partial && known && retained.is_empty() && removed.is_empty() {
                        results::reclassify_partial(tx, &id, &proven)?;
                        Effect::Verified
                    } else {
                        results::reclassify_beside(tx, &id, &removed, Files::All, &proven)?;
                        Effect::Verified
                    };
                    let cursor = ledger::replace_exact(tx, &exact)?;
                    ledger::unlooked::made_with(tx, &id, installs.as_ref(), folders.as_ref())?;
                    if let Some(owner) = &first {
                        ledger::unlooked::looked(tx, &id, owner)?;
                    }
                    // Row 032-448: the same transaction lists this checked revision.
                    let before = if partial {
                        ledger::refined::pending(tx, &cursor)?
                    } else {
                        ledger::refined::applied(tx, &cursor)?
                    };
                    ledger::unanswered::note(tx, &cursor, before, unfinished)?;
                    let sweep = inventory.sweep(tx)?;
                    Ok((
                        Commit {
                            retained,
                            looked: first.is_some(),
                            cursor: Some(cursor),
                            growth: Some(growth),
                            notifications,
                            // Even the first project scan belongs to a quiet
                            // writer, never to the publication transaction.
                            sweep: match sweep {
                                Some(s) if !s.is_whole() => s.until(tx, end)?,
                                _ => sweep,
                            },
                            ..Default::default()
                        },
                        effect.and_taken(taken, step),
                    ))
                });
                let next: Arc<Parts> = Arc::new(move |from| {
                    let (shared, last) = (shared.clone(), last.clone());
                    Job::with_history(root.clone(), Priority::Reconcile, move |tx, proof| {
                        let start = Instant::now();
                        let Some(from) = from else {
                            return last(tx, proof, start);
                        };
                        let next = shared.prepare(tx, from, start + PART)?;
                        // An ordinary repository needs one transaction.
                        if (from, next) == (0, None) {
                            return last(tx, proof, start + PART);
                        }
                        let commit = Commit {
                            part: Some(next),
                            ..Default::default()
                        };
                        // No key, state or classification moved.
                        let effect = Effect::Files {
                            dirty: vec![],
                            inventory: None,
                        };
                        Ok((commit, effect))
                    })
                });
                let first = next(Some(0));
                parts = Some(next);
                first
            }
            Write::Kept(index, files) => self.keep(index, files, at)?,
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
                let stores = batch.files.iter();
                let stores =
                    stores.filter(|f| f.decision == Decision::Accepted && !f.key.is_empty());
                let stores = stores.map(|f| (f.file.clone(), f.key.clone())).collect();
                let more = engine.runs_more();
                let mut results = results::capture(engine)?;
                results.checkpoint_id = checkpoint(engine);
                if self.scratch.is_live() {
                    let store = self.scratch.database(squeal_store::StoreKind::Main)?;
                    // Name the directory in this transaction. Transfer the
                    // output only once it cannot crowd out the result.
                    match engine.reserve_archive(store.parent().unwrap()) {
                        Ok(dest) => {
                            results.log_dir = dest.path().to_string_lossy().into_owned();
                            archive = Some(dest);
                        }
                        Err(e) => {
                            eprintln!("squeal: saving output for run {}: {e}", batch.run.run_id)
                        }
                    }
                }
                let delta = inventory::Delta::capture(engine)?;
                let priority = if engine
                    .active_tiers()
                    .next()
                    .is_some_and(|tier| tier.kind == Kind::Edit)
                {
                    Priority::Edit
                } else {
                    Priority::Ledger
                };
                Job::journal(id.clone(), priority, move |tx, _| {
                    let mut dirty = results.touched();
                    if !claims.is_empty() {
                        let mut clear = tx.prepare(
                            "UPDATE main.test_file_keys SET pending=NULL WHERE worktree_id=?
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
                    let (notifications, looks) = results::apply_with_looks(tx, &results)?;
                    dirty.extend(results.touched_setups(&notifications));
                    // After `apply`, which classifies a result accepted at the
                    // row's own key `current` with or without the mark. The
                    // mark stays `queued` up to this run's own commit.
                    if !settled.is_empty() {
                        let mut owed = tx.prepare(
                            "UPDATE main.test_file_keys SET pending=NULL WHERE worktree_id=?
                        AND project=? AND path=? AND key=? AND pending='queued'",
                        )?;
                        for (f, key) in &settled {
                            owed.execute((&id, &f.project, &f.path, key))?;
                        }
                    }
                    let (growth, taken, step) = shared::publish(tx, &id, &delta, None)?;
                    // Only the saved files moved here, whatever the list held
                    // before: no listing follows a run whose reads its key held
                    // already (032-602).
                    let effect = Effect::Files {
                        dirty,
                        inventory: None,
                    };
                    Ok((
                        Commit {
                            notifications,
                            looks,
                            growth: Some(growth),
                            ..Default::default()
                        },
                        effect.and_taken(taken, step),
                    ))
                })
                .result_commit(&self.first_result)
                .stores(stores, more)
            }
        };
        Ok(Pending {
            incarnation: self.incarnation.clone(),
            token,
            request: Request::new(job),
            archive,
            parts,
        })
    }
}
