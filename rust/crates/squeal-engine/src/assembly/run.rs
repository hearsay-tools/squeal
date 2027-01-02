//! The terminal report is evidence only after a new, full observation.
use super::*;
use crate::{
    outcomes::{Completion, Current, Decision, End, Next, Rest, Words},
    revision::Disk,
};
use host::{Run, outlived};
use squeal_scheduler::{Allocation, End as Finish, Kind, Report, Tier};
use squeal_wire::{ClientError, runner::CancelDelivery};

/// Dispatch facts for the writer (032-64). `batch.run.run_id` is the id sent
/// to the host. `batch.files` has one `file` per original selection, in order,
/// even after relisting, cancellation or loss. Never substitute live inventory.
pub struct PendingRun<'a> {
    pub batch: &'a ResultBatch,
    /// Epoch milliseconds at launch, not the monotonic tier clock or `batch.at`.
    pub started_at: i64,
    /// Run scratch. This path disappears at ack even if its writer is retiring.
    pub log_dir: &'a Path,
}

mod claims;
mod flight;
mod kept;
mod launch;
mod poll;
mod setups;
mod unresolved;
mod warmup;
mod workers;
pub(super) use flight::Flight;
pub(super) use kept::Kept;
pub use unresolved::Unresolved;
impl WorktreeEngine {
    /// Available exactly during `Write::Results`. Copy with that token outside
    /// the transaction. Retry unchanged on rollback. Commit before exact ack.
    pub fn pending_run(&self) -> Option<PendingRun<'_>> {
        let batch = self.outcomes.pending()?;
        let flight = self.flights.first()?;
        Some(PendingRun {
            batch,
            started_at: flight.started_at?,
            log_dir: &flight.logs.path,
        })
    }

    /// The pending run's one-minute load per CPU at launch, if observed.
    pub fn pending_tier_load(&self) -> Option<f64> {
        self.outcomes.pending()?;
        self.flights.first()?.tier_load
    }

    /// The reason belongs to the pending run, not to the subsequent discovery.
    pub fn pending_not_run(&self) -> Option<&Value> {
        self.outcomes.pending()?;
        let f = self.flights.first()?;
        if !f.routed {
            return None;
        }
        f.valid_report()?.get("notRun")
    }
    /// The run looked at a name in `.git` that no key holds. At the same key the
    /// next one does so too, so if this file rests, no time ends that (032-872).
    fn waits_for_edit(&self, f: &Flight, file: &TestFileRef, id: FileId) -> bool {
        let sent = self.scheduler.selected(f.tier.id, id);
        let now = self.inventory.index.as_ref();
        let now = now.and_then(|i| i.get(&self.ledger, file));
        let still = || sent.zip(now).is_some_and(|(sent, now)| sent.key == now.key);
        !f.bar_all && !f.moved_key(id) && f.looked_in_vain(file) && still()
    }

    pub(super) fn finish(&mut self, at: i64) -> io::Result<()> {
        self.finish_after(at, false)
    }

    /// `unmoved`: a full pass since the run found nothing to accept.
    pub(super) fn finish_after(&mut self, at: i64, unmoved: bool) -> io::Result<()> {
        if self.gate.moved() {
            self.invalidate_hosts();
            self.reconcile();
        }
        self.note_names();
        let again = self.judge_folders();
        let f = self.flights.first().unwrap();
        // Even a cancelled tier can carry whole files. Discovery can
        // replace the listing host, but cannot attest a different producer.
        let unproven: HashSet<_> = if f.needs_proof() && !self.environment_matches(f) {
            f.completions()
                .iter()
                .filter_map(TestFileRef::from_json)
                .collect()
        } else {
            HashSet::new()
        };
        let inv = &self.inventory;
        let rests = f.files.iter().zip(&f.tier.files).filter_map(|(file, &id)| {
            let rest = self.scheduler.rests_if_refused(f.tier.id, id)?;
            let key = inv.index.as_ref().and_then(|i| i.get(&self.ledger, file));
            let rest = Rest {
                previous: rest.previous,
                runs: rest.runs,
                next: match rest.wait_ms {
                    Some(_) if f.env.contains_key(&id) && !f.moved_key(id) && !f.bar_all => {
                        Next::Env
                    }
                    Some(_) if self.waits_for_edit(f, file, id) => Next::Names,
                    Some(_) if rest.names => Next::Names,
                    Some(ms) => Next::At(at.saturating_add(ms as i64)),
                    None => {
                        let group = &self.config.facts.groups()[inv.owner(id)];
                        Next::Group {
                            name: group.name.to_string(),
                            commit: group.at == "commit",
                        }
                    }
                },
                listings: key.map(|key| key.listings.clone()).unwrap_or_default(),
                names: rest.names,
                itself: rest.itself,
                outside: (f.moved.folders.iter())
                    .filter(|_| f.moved.users.contains(&id))
                    .map(|(folder, file)| format!("{folder}/{file}"))
                    .collect(),
            };
            Some((file.clone(), rest))
        });
        let rests = rests.collect();
        self.outcomes.rests(f.sequence, rests);
        let words = Words {
            runner: self.config.hosts[f.part].runner().into(),
            loss: f.loss.clone(),
            starved: f.ended.is_some_and(|n| {
                squeal_wire::memory::ended(&self.reg.vmstat).is_some_and(|now| now != n)
            }),
            limit: self.config.timeout,
            splits: !(self.scheduler).leaves_unknown(f.tier.id, Finish::TimedOut, None),
        };
        self.outcomes.words(f.sequence, words);
        let ignores = |name: &str| self.listing.git_ignores(name);
        let runner = self.config.hosts[f.part].runner();
        let loads = |name: &str| crate::keying::loads(runner, Some(name.as_bytes()));
        let tracks = |id, name: &str| self.listing.git_tracks(id, name);
        let report = f.valid_report();
        self.outcomes
            .doubt(f.sequence, &self.ledger, report, ignores, tracks, loads);
        let tentative = self.tentative_inventory();
        let batch = self.outcomes.finish_with_source(
            f.sequence,
            f.completion(),
            &self.ledger,
            || Disk::new(self.reg.env.root(), self.listing.format(), || at),
            at,
            |file| {
                let id = inv.id(&self.ledger, file)?;
                if unproven.contains(file)
                    || f.bar_all
                    || f.barred.contains(&id)
                    || matches!(
                        inv.saves(&self.ledger, id, tentative),
                        Some(Saving::NotYet(_))
                    )
                {
                    return None;
                }
                let by_run = f.by_run.contains(&id);
                // Another choice of tests is due at any key.
                let settled = f.settled(f.machines.contains_key(file));
                let chosen = settled.is(inv.selection(&file.project));
                let top = self.listing.top();
                let of_key = |current: Current| {
                    let mut current = current.with_top(top);
                    current.by_run = by_run;
                    let current = if chosen { current } else { current.exact() };
                    if unmoved { current.unmoved() } else { current }
                };
                let index = inv.index.as_ref()?;
                if let Some(machine) = f.machines.get(file) {
                    return index
                        .remote_current(&self.ledger, file, machine)
                        .map(of_key);
                }
                let mut current = of_key(index.finishing(&self.ledger, file)?);
                if let Some(paths) = f.env.get(&id) {
                    for &p in paths {
                        if !self.keying.is_setting(&self.ledger, file, index, p) {
                            return None;
                        }
                        current.loaded.push(p);
                    }
                }
                if let Some(name) = self.config.hosts[inv.part(id)].remote() {
                    current = current.on_remote(name);
                }
                Some(current)
            },
        );
        let batch = match batch {
            Ok(batch) => batch,
            Err(e) => return self.last_look_failed(e),
        };
        // The outcome decoder also validates result and file-error identities.
        // Exact completions alone cannot leave admission open after rejection.
        let invalid = batch.end == End::Invalid
            || batch
                .files
                .iter()
                .any(|file| file.decision == Decision::Invalid);
        if invalid {
            (self.reg.log_host)(&format!("run {}: invalid run report", f.run));
        } else if let Some(reason) = batch
            .failure
            .as_ref()
            .filter(|_| f.valid_report().is_some_and(|r| r.get("notRun").is_some()))
        {
            (self.reg.log_host)(&format!("run {}: {reason}", f.run));
        } else {
            for file in &batch.files {
                if file.decision == Decision::Unknown
                    && batch.end == End::Completed
                    && let Some(reason) = file.states.iter().find_map(|s| s.summary.as_ref())
                {
                    (self.reg.log_host)(&format!("run {}: {}: {reason}", f.run, file.file.path));
                }
            }
        }
        if !f.others.is_empty() {
            self.outcomes
                .other_machines(&f.others, inv.index.as_ref().unwrap());
        }
        self.outcomes.tell_setups(|name| {
            let project = self.inventory.projects.get(name);
            project.is_some_and(|&p| self.scheduler.starts_again(p))
        });
        if invalid {
            self.reconcile();
        }
        self.looks.last = (0, 0);
        self.submit()?;
        if again {
            self.restart_hosts(); // see `relist_for_folders`
            self.reconcile();
        }
        Ok(())
    }
    pub(super) fn note_names(&mut self) {
        let top = self.listing.top();
        self.scheduler.note_names(top.names.as_ref(), top.moved);
    }

    pub(super) fn accept_results(&mut self) -> io::Result<()> {
        if let Err(e) = self.reap_finished() {
            self.last_loss = Some(format!("retirement: {e}"));
        }
        let mut f = self.flights.remove(0);
        if !self.flights.iter().any(|f| self.proves(f)) {
            self.gather.ends();
        }
        self.planner_wake = None;
        let accepted = (self.outcomes.pending().unwrap().files.iter())
            .all(|file| file.decision == Decision::Accepted);
        let check = self.scheduler.keeps_process(f.tier.id);
        let keep = f.beside_batch()
            && self.state == State::Ready
            && f.epoch == self.ledger.epoch()
            && f.withdrawals == self.withdrawals
            && self.environment_matches(&f)
            && f.owned.as_ref().is_some_and(Host::healthy)
            && accepted;
        if f.outlived() {
            if let Err(e) = self.end_outlived(&mut f) {
                self.last_loss = Some(format!("ending the runner of {}: {e}", f.run));
            }
        } else if keep {
            self.parked_beside = f.owned.take().map(|host| (f.tier.lane, host));
        } else if let Err(e) = self.leave_pass(&mut f, check, accepted) {
            self.last_loss = Some(format!("retiring {}: {e}", f.run));
        }
        let written = self.close_folders(&mut f);
        let batch = self.outcomes.pending().unwrap();
        self.inventory.record_selection(&f, batch);
        if f.routed {
            self.remote.inputs.lock().unwrap().release(&f.run);
            let sent = |&id| self.scheduler.selected(f.tier.id, id);
            let keys = f.tier.files.iter().map(sent);
            let keys = keys.map(|w| w.map_or(String::new(), |w| w.key.clone()));
            self.remote
                .remember(f.valid_report(), batch, keys.collect());
        }
        let pairs = batch.files.iter().zip(&f.tier.files);
        let still: Vec<_> = pairs
            .filter(|(file, id)| self.waits_for_edit(&f, &file.file, **id))
            .map(|(_, &id)| id)
            .collect();
        let end = f.end(batch);
        let (failed, started) = f.setups(batch);
        if !failed.is_empty() {
            self.setup_failed_at = setups::now();
        }
        let outdated = self.outdated(&f, batch);
        // What moved their folders has left nobody behind.
        if let Some(index) = &self.inventory.index {
            let saved = batch.files.iter();
            for file in saved.filter(|f| f.decision == Decision::Accepted) {
                if let Some(key) = index.get(&self.ledger, &file.file) {
                    self.listing.rests_no_more(|dir| key.lists(dir));
                }
            }
        }
        if let Some(kit) = &mut self.kit {
            kit.run = Some(kit::KitRun {
                delivered: f.delivered(),
                raw: f.report,
                learned: f.learned,
                committed: batch.clone(),
            });
        }
        // Settled at the key its run was stored under. The publication of that
        // key may have queued it, or left the entry at the one before.
        let grown = batch.files.iter().zip(&f.tier.files).filter(|(file, id)| {
            let sent = self.scheduler.selected(f.tier.id, **id);
            file.decision == Decision::Accepted && sent.is_some_and(|w| w.key != file.key)
        });
        let grown: Vec<_> = grown
            .map(|(file, &id)| self.work(&self.inventory, id, &file.file))
            .collect();
        let reports = batch
            .files
            .iter()
            .zip(f.tier.files.iter().copied())
            .filter_map(|(file, id)| Some((id, self.heard(id, file)?)))
            .collect::<Vec<_>>();
        let ran = batch.files.iter();
        if let Some(ms) = ran.filter_map(|f| plan::took(&f.states)).max() {
            self.scheduler.took(f.tier.id, ms);
        }
        (self.scheduler).note_setups(f.tier.id, failed, started, f.fresh);
        self.scheduler.finish(f.tier.id, end, reports);
        for id in still {
            self.scheduler.wait_for_edit(id);
        }
        if !f.bar_all {
            for id in f
                .env
                .keys()
                .filter(|id| !f.barred.contains(id) && !f.by_run.contains(id))
            {
                self.scheduler.wait_for_edit(*id);
            }
        }
        for work in grown {
            self.scheduler.cached(work);
        }
        for id in written {
            self.scheduler.rest_briefly(id);
        }
        let broken = !batch.setups.failed.is_empty();
        self.outcomes.ack(batch.seq)?;
        self.suspect_folders(&f.tier.files, &f.files);
        if broken {
            self.settle_held();
        }
        self.run_again(outdated, f.tier.kind, f.tier.many);
        for id in f.tier.files {
            self.edit_moves.settle(id, &self.scheduler);
        }
        if let Some((lane, _)) = &self.parked_beside
            && !self.scheduler.has_batch(*lane)
            && let Err(e) = self.close_beside()
        {
            self.last_loss = Some(format!("retiring beside session: {e}"));
        }
        if let Err(e) = self.release_logs(f.logs) {
            self.last_loss = Some(format!("run log cleanup: {e}"));
        }
        Ok(())
    }
}
