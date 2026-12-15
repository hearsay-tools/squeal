//! The terminal report is evidence only after a new, full observation.
use super::*;
use crate::{
    outcomes::{Completion, Decision, End},
    revision::Disk,
};
use host::Run;
use squeal_scheduler::{Allocation, End as Finish, Kind, Report, Tier};
use squeal_wire::{ClientError, runner::Pending};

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

pub(super) struct Flight {
    pub started_at: Option<i64>,
    pub tier: Tier,
    pub selection: Option<std::sync::Arc<str>>,
    pub logs: logs::RunLogs,
    sequence: u64,
    pub(super) part: usize,
    pub(super) call: Option<Run>,
    cancel: Option<Pending<bool>>,
    stop_at: Option<u64>,
    timed_out: bool,
    not_started: bool,
    pub remote: Option<String>,
    pub routed: bool,
    machines: HashMap<TestFileRef, String>,
    pub report: Option<Value>,
    pub learned: Option<Value>,
    pub barred: HashSet<FileId>,
    pub bar_all: bool,
}
impl Flight {
    pub fn active(&self) -> bool {
        self.call.is_some()
    }
    pub fn stop(&mut self, hosts: &mut [Host], timeout: bool, budget: Duration) -> io::Result<()> {
        let Some(call) = &self.call else {
            return Ok(());
        };
        if self.stop_at.is_none() {
            self.timed_out = timeout;
            self.cancel = call.stop(&mut hosts[self.part], budget)?;
        }
        Ok(())
    }
    pub fn cancel(
        &mut self,
        hosts: &mut [Host],
        now: u64,
        budget: Duration,
        timeout: bool,
    ) -> io::Result<()> {
        self.stop(hosts, timeout, budget)?;
        self.stop_at
            .get_or_insert(now.saturating_add(budget.as_millis() as u64));
        Ok(())
    }
    pub fn lost(&mut self) {
        self.bar_all = true;
        self.call = None;
        self.cancel = None;
        self.report = None;
    }
    pub fn without_report(&self) -> bool {
        !self.active() && self.report.is_none()
    }
    fn completion(&self) -> Completion<'_> {
        if self.not_started {
            Completion::NotStarted
        } else if self.timed_out {
            Completion::TimedOut(self.report.as_ref())
        } else {
            match self.report.as_ref() {
                None => Completion::Lost,
                Some(report) if self.stop_at.is_some() => Completion::Cancelled(Some(report)),
                Some(report) => Completion::Report(report),
            }
        }
    }
}
impl WorktreeEngine {
    /// Available exactly during `Write::Results`. Copy with that token outside
    /// the transaction. Retry unchanged on rollback. Commit before exact ack.
    pub fn pending_run(&self) -> Option<PendingRun<'_>> {
        let batch = self.outcomes.pending()?;
        let flight = self.flight.as_ref()?;
        Some(PendingRun {
            batch,
            started_at: flight.started_at?,
            log_dir: &flight.logs.path,
        })
    }

    pub fn cancel(&mut self) -> io::Result<()> {
        if let Some(f) = &mut self.flight
            && f.active()
        {
            f.cancel(&mut self.hosts, self.now, self.reg.close_timeout, false)?;
        }
        Ok(())
    }
    pub(super) fn launch(&mut self, tier: Tier) -> io::Result<()> {
        // Policy reload replaces the planner. Its local ids can repeat, outcome ids cannot.
        self.sequence = self
            .sequence
            .checked_add(1)
            .ok_or_else(|| io::Error::other("run sequence exhausted"))?;
        let seq = self.sequence;
        let run = format!("{}-{seq}", self.reg.incarnation);
        let part = self.inventory.part(tier.files[0]);
        let promoted = matches!(tier.kind, Kind::Batch | Kind::Edit);
        let route = if promoted {
            self.reg.promoted
        } else {
            self.reg.background
        };
        let routed = matches!(self.hosts[part], Host::Routed(_));
        if !routed
            && (matches!(tier.allocation, Allocation::Remote(_))
                || matches!(route, Placement::Remote(_)))
        {
            return Err(io::Error::other("remote tier requires a remote executor"));
        }
        let index = self.inventory.index.as_ref().unwrap();
        let remote = self.config.hosts[part].remote();
        let mut files = vec![];
        let mut selected = vec![];
        for &id in &tier.files {
            let file = self.inventory.file(&self.ledger, id);
            let key = self.inventory.key(&self.ledger, &file);
            if self.inventory.part(id) != part
                || self
                    .scheduler
                    .selected(tier.id, id)
                    .is_none_or(|w| w.key != key)
            {
                return Err(io::Error::other("stale scheduler selection"));
            }
            let selection = index
                .selection(&self.ledger, &file)
                .ok_or_else(|| io::Error::other("expired selection"))?;
            selected.push(match &remote {
                Some(name) => selection.on_remote(name),
                None => selection,
            });
            files.push(file);
        }
        if routed {
            self.remote
                .inputs
                .lock()
                .unwrap()
                .select(&run, &files, index, &self.ledger)?;
        }
        // A grant can arrive after selection's last disk observation.
        if !self.check_project_nodes() {
            self.scheduler.finish(tier.id, Finish::NotStarted, []);
            return Ok(());
        }
        let timeout = self.config.timeout;
        let workers = match tier.allocation {
            Allocation::Local(n) | Allocation::Remote(Some(n)) => n,
            _ => files.len(),
        };
        let workers = i64::try_from(workers).map_err(io::Error::other)?;
        let logs = logs::RunLogs::dispatch(
            self.reg.env.temp(),
            matches!(self.hosts[part], Host::Js(_) | Host::Routed(_)),
        )?;
        let mut options = object! {
            "runId" => run.clone(),
            "logDir" => text(logs.writer())?,
            "timeoutMs" => timeout.map_or(Value::Null, |ms| Value::from(ms as i64)),
            "workers" => workers,
            "beforeForce" => true
        };
        if routed && let Value::Object(o) = &mut options {
            o.insert("background", !promoted);
            if tier.kind == Kind::Slow {
                let group = &self.config.facts.groups()[self.inventory.owner(tier.files[0])];
                o.insert(
                    "lane",
                    format!(
                        "{}:{}",
                        if group.name == "slow" {
                            "slow"
                        } else {
                            "group"
                        },
                        group.name
                    ),
                );
            }
        }
        let budget = Duration::from_millis(timeout.unwrap_or(3_600_000))
            .saturating_add(self.reg.close_timeout);
        if let Err(e) = self.outcomes.start(seq, run, &self.ledger, selected) {
            logs.cleanup()?;
            return Err(e);
        }
        let call = self.hosts[part].run(&files, options, budget);
        self.flight = Some(Flight {
            tier,
            selection: self.inventory.selection(&files[0].project).cloned(),
            logs,
            started_at: None,
            sequence: seq,
            part,
            call: None,
            cancel: None,
            stop_at: None,
            timed_out: false,
            not_started: call.is_err(),
            remote,
            routed,
            machines: HashMap::new(),
            report: None,
            learned: None,
            barred: HashSet::new(),
            bar_all: false,
        });
        self.flight.as_mut().unwrap().call = Some(call.map_err(io::Error::other)?);
        Ok(())
    }
    pub(super) fn poll_run(&mut self) -> io::Result<()> {
        let Some(f) = self.flight.as_mut().filter(|f| f.active()) else {
            return Ok(());
        };
        if let Some(answer) = f.cancel.as_mut().and_then(Pending::try_take) {
            f.cancel = None;
            answer.map_err(io::Error::other)?;
        }
        if let Some(reply) = f.call.as_mut().unwrap().try_take() {
            f.call = None;
            let mut report = reply.map_err(|e| {
                f.timed_out |= matches!(
                    e,
                    ClientError::Lost {
                        timed_out: true,
                        ..
                    }
                );
                io::Error::other(e)
            })?;
            if f.routed {
                let files = f
                    .tier
                    .files
                    .iter()
                    .map(|&id| self.inventory.file(&self.ledger, id))
                    .collect::<Vec<_>>();
                f.machines = remote::provenance(
                    &mut report,
                    &files,
                    self.inventory.index.as_ref().unwrap(),
                )?;
                self.outcomes.proven_placement(f.sequence, &f.machines);
            }
            f.report = Some(report);
            self.state = State::Dirty;
            self.watch.request_reconcile();
        } else if f.stop_at.is_some_and(|end| end <= self.now) {
            return Err(io::Error::other(
                "run did not stop within cancellation grace",
            ));
        } else if f.tier.deadline.is_some_and(|d| d <= self.now) {
            f.cancel(&mut self.hosts, self.now, self.reg.close_timeout, true)?;
        }
        Ok(())
    }
    pub(super) fn finish(&mut self, at: i64) -> io::Result<()> {
        let f = self.flight.as_ref().unwrap();
        let inv = &self.inventory;
        self.outcomes.finish_with_source(
            f.sequence,
            f.completion(),
            &self.ledger,
            || Disk::new(self.reg.env.root(), self.listing.format(), || at),
            at,
            |file| {
                let id = inv.id(&self.ledger, file)?;
                if f.bar_all || f.barred.contains(&id) || inv.incomplete(id).is_some() {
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
                    current = crate::outcomes::Current::verified_remote(
                        inv.key(&self.ledger, file),
                        name,
                    );
                }
                Some(current)
            },
        )?;
        self.submit()
    }
    pub(super) fn accept_results(&mut self) -> io::Result<()> {
        if let Err(e) = self.reap_finished() {
            self.last_loss = Some(format!("retirement: {e}"));
        }
        let f = self.flight.take().unwrap();
        let batch = self.outcomes.pending().unwrap();
        self.inventory.record_selection(&f, batch);
        if f.routed {
            self.remote.remember(f.report.as_ref(), batch);
        }
        let end = match batch.end {
            End::Completed => Finish::Completed,
            End::TimedOut => Finish::TimedOut,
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
        if let Err(e) = self.release_logs(f.logs) {
            self.last_loss = Some(format!("run log cleanup: {e}"));
        }
        Ok(())
    }
}
