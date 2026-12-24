//! The terminal report is evidence only after a new, full observation.
use super::*;
use crate::{
    outcomes::{Completion, Decision, End},
    revision::Disk,
};
use host::Run;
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
mod launch;
mod poll;
pub(super) use flight::Flight;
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
    pub(super) fn finish(&mut self, at: i64) -> io::Result<()> {
        self.finish_after(at, false)
    }

    /// `unmoved`: a full pass since the run found nothing to accept.
    pub(super) fn finish_after(&mut self, at: i64, unmoved: bool) -> io::Result<()> {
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
        let last = f.files.iter().zip(&f.tier.files);
        let last = last.filter(|&(_, &id)| self.scheduler.last_try(f.tier.id, id));
        let last = last.map(|(file, _)| file.clone()).collect();
        self.outcomes.last_tries(f.sequence, last);
        let inv = &self.inventory;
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
                    || inv.incomplete(id).is_some()
                {
                    return None;
                }
                if let Some(machine) = f.machines.get(file) {
                    return inv
                        .index
                        .as_ref()?
                        .remote_current(&self.ledger, file, machine);
                }
                let mut current = inv.index.as_ref()?.current(&self.ledger, file)?;
                if let Some(name) = self.config.hosts[inv.part(id)].remote() {
                    current = current.on_remote(name);
                }
                Some(if unmoved { current.unmoved() } else { current })
            },
        )?;
        // The outcome decoder also validates result and file-error identities.
        // Exact completions alone cannot leave admission open after rejection.
        let invalid = batch.end == End::Invalid
            || batch
                .files
                .iter()
                .any(|file| file.decision == Decision::Invalid);
        if !f.others.is_empty() {
            self.outcomes
                .other_machines(&f.others, inv.index.as_ref().unwrap());
        }
        if invalid {
            self.reconcile();
        }
        self.submit()
    }
    /// 032-566. The run is kept under a key it was not selected with, so
    /// the scheduler has the file in the queue for that key.
    fn settle_grown(&mut self, accepted: &[(FileId, TestFileRef, String)]) {
        for (id, file, key) in accepted {
            let waits = self.scheduler.state(*id).is_some_and(|(work, phase)| {
                work.key == *key && matches!(phase, Phase::Queued | Phase::Unknown)
            });
            if waits && self.inventory.contains(*id) {
                let work = self.work(&self.inventory, *id, file);
                if work.key == *key {
                    self.scheduler.cached(work);
                }
            }
        }
    }
    pub(super) fn accept_results(&mut self) -> io::Result<()> {
        if let Err(e) = self.reap_finished() {
            self.last_loss = Some(format!("retirement: {e}"));
        }
        let mut f = self.flights.remove(0);
        self.planner_wake = None;
        let keep = f.beside_batch()
            && self.state == State::Ready
            && f.epoch == self.ledger.epoch()
            && f.withdrawals == self.withdrawals
            && self.environment_matches(&f)
            && f.owned.as_ref().is_some_and(Host::healthy)
            && self
                .outcomes
                .pending()
                .unwrap()
                .files
                .iter()
                .all(|file| file.decision == Decision::Accepted);
        if keep {
            self.parked_beside = f.owned.take().map(|host| (f.tier.lane, host));
        } else if let Some(host) = f.owned.take()
            && let Err(e) = self.retire_pass(host, Some(&f.logs))
        {
            self.last_loss = Some(format!("retiring {}: {e}", f.run));
        }
        let batch = self.outcomes.pending().unwrap();
        let accepted = batch.files.iter().zip(&f.tier.files);
        let accepted = accepted.filter(|(file, _)| file.decision == Decision::Accepted);
        let grown: Vec<_> = accepted
            .map(|(file, &id)| (id, file.file.clone(), file.key.clone()))
            .collect();
        self.inventory.record_selection(&f, batch);
        if f.routed {
            self.remote.inputs.lock().unwrap().release(&f.run);
            self.remote.remember(f.valid_report(), batch);
        }
        let returned = f.returned();
        if let Some(kit) = &mut self.kit {
            kit.run = Some(kit::KitRun {
                delivered: f.delivered(),
                raw: f.report,
                learned: f.learned,
                committed: batch.clone(),
            });
        }
        let end = match batch.end {
            End::NotStarted if f.not_started => Finish::NotStarted,
            End::Completed => Finish::Completed,
            End::TimedOut => Finish::TimedOut,
            End::Cancelled if returned => Finish::Returned,
            End::Cancelled => Finish::Cancelled,
            _ => Finish::Lost,
        };
        let reports = batch
            .files
            .iter()
            .zip(f.tier.files)
            .filter_map(|(file, id)| {
                let report = match file.decision {
                    _ if self.inventory.incomplete(id).is_some() => Report::Unknown,
                    Decision::Accepted => Report::Accepted,
                    Decision::Unstable | Decision::Stale => Report::Unstable,
                    Decision::Cancelled | Decision::TimedOut => return None,
                    _ => Report::Unknown,
                };
                Some((id, report))
            });
        self.scheduler.finish(f.tier.id, end, reports);
        self.outcomes.ack(batch.seq)?;
        self.settle_grown(&grown);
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
