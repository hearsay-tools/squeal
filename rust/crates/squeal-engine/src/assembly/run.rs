//! The terminal report is evidence only after a new, full observation.
use super::*;
use crate::{
    outcomes::{Completion, Decision, End},
    revision::Disk,
};
use squeal_scheduler::{Allocation, End as Finish, Kind, Report, Tier};
use squeal_wire::{Cancel, ClientError, Event, runner::Pending};

pub(super) struct Flight {
    pub tier: Tier,
    sequence: u64,
    part: usize,
    call: Option<Pending<Value>>,
    cancel: Option<Pending<bool>>,
    stop_at: Option<u64>,
    timed_out: bool,
    report: Option<Value>,
    pub learned: Option<Value>,
    pub barred: HashSet<FileId>,
    pub bar_all: bool,
}
impl Flight {
    pub fn active(&self) -> bool {
        self.call.is_some()
    }
    pub fn stop(
        &mut self,
        hosts: &mut [Session],
        timeout: bool,
        budget: Duration,
    ) -> io::Result<()> {
        let Some(call) = &self.call else {
            return Ok(());
        };
        if self.stop_at.is_none() {
            self.timed_out = timeout;
            self.cancel = Some(
                hosts[self.part]
                    .cancel(call.id(), Cancel::Stop, None, budget)
                    .map_err(io::Error::other)?,
            );
        }
        Ok(())
    }
    pub fn cancel(
        &mut self,
        hosts: &mut [Session],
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
    fn completion(&self) -> Completion<'_> {
        if self.timed_out {
            Completion::TimedOut(self.report.as_ref())
        } else if self.report.is_none() {
            Completion::Lost
        } else if self.stop_at.is_some() {
            Completion::Cancelled(self.report.as_ref())
        } else {
            Completion::Report(self.report.as_ref().unwrap())
        }
    }
}
impl WorktreeEngine {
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
        if matches!(tier.allocation, Allocation::Remote(_)) || matches!(route, Placement::Remote(_))
        {
            return Err(io::Error::other("remote tier requires a remote executor"));
        }
        let index = self.inventory.index.as_ref().unwrap();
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
            selected.push(
                index
                    .selection(&self.ledger, &file)
                    .ok_or_else(|| io::Error::other("expired selection"))?,
            );
            files.push(file);
        }
        let timeout = self.config.timeout;
        let workers = match tier.allocation {
            Allocation::Local(n) => n,
            _ => files.len(),
        };
        let options = object! {"runId"=>run.clone(),"logDir"=>text(self.reg.env.temp())?,"timeoutMs"=>timeout.map_or(Value::Null,|ms|Value::from(ms as i64)),"workers"=>workers as i64,"beforeForce"=>true};
        let budget = Duration::from_millis(timeout.unwrap_or(3_600_000))
            .saturating_add(self.reg.close_timeout);
        self.outcomes.start(seq, run, &self.ledger, selected)?;
        let call = self.hosts[part].run(&files, options, budget);
        self.flight = Some(Flight {
            tier,
            sequence: seq,
            part,
            call: None,
            cancel: None,
            stop_at: None,
            timed_out: false,
            report: None,
            learned: None,
            barred: HashSet::new(),
            bar_all: false,
        });
        self.flight.as_mut().unwrap().call = Some(call.map_err(io::Error::other)?);
        Ok(())
    }
    /// Return true when the event budget was consumed. Drain before using HostValues.
    pub(super) fn drain(&mut self, sink: &mut impl FnMut(Event)) -> io::Result<bool> {
        for (part, h) in self.hosts.iter_mut().enumerate() {
            for i in 0..64 {
                let Some(event) = h.try_event() else { break };
                self.events = self.events.saturating_add(1);
                match &event {
                    Event::BeforeForce { run, .. } => {
                        let id = *run;
                        sink(event);
                        h.forced(id).map_err(io::Error::other)?;
                    }
                    Event::FileEnded { run, test_file } => {
                        if let Some(f) = &self.flight
                            && f.part == part
                            && f.call.as_ref().is_some_and(|p| p.id() == *run)
                            && let Some(file) = TestFileRef::from_json(test_file)
                            && let Some(id) = self.inventory.id(&self.ledger, &file)
                        {
                            self.scheduler.file_ended(f.tier.id, id);
                        }
                        sink(event);
                    }
                    _ => sink(event),
                }
                if i == 63 {
                    return Ok(true);
                }
            }
            if let Some(e) = h.lost() {
                return Err(io::Error::other(e.clone()));
            }
        }
        Ok(false)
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
            let report = reply.map_err(|e| {
                f.timed_out |= matches!(
                    e,
                    ClientError::Lost {
                        timed_out: true,
                        ..
                    }
                );
                io::Error::other(e)
            })?;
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
    pub(super) fn learn(&mut self) -> io::Result<()> {
        let Some(f) = &mut self.flight else {
            return Ok(());
        };
        let Some(v) = &f.report else { return Ok(()) };
        if f.learned.is_some()
            || v.get("observed").is_none() && v.get("environmentObserved").is_none()
        {
            return Ok(());
        }
        if [
            "remote",
            "fileRemotes",
            "executedCore",
            "fileCores",
            "remoteRuntimeUnmade",
        ]
        .iter()
        .any(|field| v.get(field).is_some())
        {
            return Ok(());
        }
        let mut evidence = squeal_json::Object::new();
        for field in ["observed", "environmentObserved"] {
            if let Some(rows) = v.get(field) {
                let selected = f
                    .tier
                    .files
                    .iter()
                    .map(|&id| self.inventory.file(&self.ledger, id))
                    .collect::<HashSet<_>>();
                for row in rows
                    .as_array()
                    .ok_or_else(|| io::Error::other("bad runtime observations"))?
                {
                    let valid = if field == "observed" {
                        TestFileRef::from_json(&row["testFile"])
                            .is_some_and(|file| selected.contains(&file))
                    } else {
                        selected
                            .iter()
                            .any(|file| Some(file.project.as_str()) == row["project"].as_str())
                    };
                    if !valid {
                        return Err(io::Error::other("runtime observation outside selection"));
                    }
                }
                evidence.insert(field, rows.clone());
            }
        }
        let learned = Value::Object(evidence);
        self.keying.learn(&mut self.ledger, &learned)?;
        f.learned = Some(learned);
        Ok(())
    }
    pub(super) fn finish(&mut self, at: i64) -> io::Result<()> {
        let f = self.flight.as_ref().unwrap();
        let mut disk = Disk::new(self.reg.env.root(), self.listing.format(), || at)?;
        let inv = &self.inventory;
        self.outcomes.finish(
            f.sequence,
            f.completion(),
            &self.ledger,
            &mut disk,
            at,
            |file| {
                let id = inv.id(&self.ledger, file)?;
                if f.bar_all || f.barred.contains(&id) {
                    return None;
                }
                inv.index.as_ref()?.current(&self.ledger, file)
            },
        )?;
        self.submit()
    }
    pub(super) fn accept_results(&mut self) -> io::Result<()> {
        let f = self.flight.take().unwrap();
        let batch = self.outcomes.pending().unwrap();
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
                    Decision::Accepted => Report::Accepted,
                    Decision::Unstable | Decision::Stale => Report::Unstable,
                    Decision::Cancelled | Decision::TimedOut => return None,
                    _ => Report::Unknown,
                };
                Some((id, report))
            });
        self.scheduler.finish(f.tier.id, end, reports);
        self.outcomes.ack(batch.seq)
    }
}
