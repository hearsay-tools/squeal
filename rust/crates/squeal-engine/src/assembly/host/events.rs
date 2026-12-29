use super::*;
use squeal_wire::Event;

impl WorktreeEngine {
    /// Return true when the event budget was consumed. Drain before using HostValues.
    pub(in crate::assembly) fn drain(&mut self, sink: &mut impl FnMut(Event)) -> io::Result<bool> {
        let mut lost = None;
        for (part, host) in self.hosts.iter_mut().enumerate() {
            let own = |f: &&Flight| f.part == part && f.owned.is_none();
            let drained = host.drain(&mut self.events, &mut |event| {
                // Several runs can share a session. A guest's lane numbers its
                // runs itself, but no file is in two of them at once.
                if let Event::FileEnded { run, test_file } = &event
                    && let Some(file) = TestFileRef::from_json(test_file)
                    && let Some(f) = self.flights.iter().filter(own).find(|f| {
                        match f.call.as_ref().map(Run::id) {
                            Some(Some(id)) => id == *run,
                            Some(None) => f.files.contains(&file),
                            None => false,
                        }
                    })
                    && let Some(id) = self.inventory.id(&self.ledger, &file)
                {
                    self.scheduler.file_ended(self.now, f.tier.id, id);
                }
                if matches!(&event, Event::Coverage(w)
                    if !self.flights.iter().filter(own).any(|f| w["runId"] == f.run.as_str()))
                {
                    return;
                }
                sink(event);
            });
            match drained {
                Ok(true) => return Ok(true),
                Ok(false) => (),
                Err(e) => {
                    lost = Some((part, e));
                    break;
                }
            }
        }
        let Some((part, e)) = lost else {
            return Ok(false);
        };
        // A session that ends while it lists is a failed runner, not a loss
        // for the others (003-52).
        if self.state == State::Discover && self.fail_part(part, &e.to_string())
            || self.lose_part(part, &e.to_string())
        {
            return Ok(true);
        }
        Err(e)
    }
}

impl Host {
    /// A pass has its own protocol ids. Never forward a beforeForce
    /// acknowledgement to the discovery session, even on the same lane.
    pub(in crate::assembly) fn drain(
        &mut self,
        events: &mut u64,
        sink: &mut impl FnMut(Event),
    ) -> io::Result<bool> {
        for i in 0..64 {
            let Some(event) = (match self {
                Host::Js(h) => h.try_event(),
                Host::Routed(r) => r.events.try_recv().ok(),
                _ => None,
            }) else {
                break;
            };
            *events = events.saturating_add(1);
            if let (Host::Js(h), Event::BeforeForce { run, .. }) = (&mut *self, &event) {
                let id = *run;
                sink(event);
                h.forced(id).map_err(io::Error::other)?;
            } else {
                sink(event);
            }
            if i == 63 {
                return Ok(true);
            }
        }
        if let Host::Js(h) = self
            && let Some(e) = h.lost()
        {
            return Err(io::Error::other(e.clone()));
        }
        Ok(false)
    }
}

/// The producer keys are frozen by the terminal result, never by a later
/// inventory lookup. Unaccepted files remain in the wire for cleanup only.
pub struct LocalCoverage {
    pub wires: Vec<Value>,
    pub keys: HashMap<TestFileRef, String>,
}

impl WorktreeEngine {
    /// The daemon has no raw event consumer. Keep just the verified
    /// wires with the dispatch that produced them, through Main commit.
    pub fn step_collect_coverage(
        &mut self,
        now: u64,
        at: i64,
        grant: impl FnMut(squeal_scheduler::Ask) -> Option<squeal_scheduler::Grant>,
        sample: impl FnOnce() -> Option<f64>,
    ) -> io::Result<u64> {
        self.step_collect(now, at, grant, sample, |_, _| {})
    }

    /// As `step_collect_coverage`, forwarding notes from discovery and run
    /// sessions (including an owned pass) to the worktree owner.
    pub fn step_collect(
        &mut self,
        now: u64,
        at: i64,
        grant: impl FnMut(squeal_scheduler::Ask) -> Option<squeal_scheduler::Grant>,
        sample: impl FnOnce() -> Option<f64>,
        mut note: impl FnMut(squeal_json::JsString, Option<squeal_json::JsString>),
    ) -> io::Result<u64> {
        let mut coverage = vec![];
        let wake = self.step_with_load(
            now,
            at,
            grant,
            |ev| match ev {
                Event::Coverage(wire) => coverage.push(wire),
                Event::Note { text, topic } => note(text, topic),
                _ => (),
            },
            sample,
        )?;
        for wire in coverage {
            self.retain_coverage(wire);
        }
        Ok(wake)
    }

    /// Call immediately after a step, before polling its publication. The
    /// host drain has already checked that this id belongs to its own lane.
    fn retain_coverage(&mut self, wire: Value) {
        if self.reg.coverage_provider.is_none()
            || self.config.policy["coverage"] != Value::Bool(true)
        {
            return;
        }
        if let Some(f) = self
            .flights
            .iter_mut()
            .find(|f| wire["runId"] == f.run.as_str())
            && matches!(
                self.config.hosts.get(f.part),
                Some(Spec::Js(runner, _)) if facts::kind(*runner).records_coverage()
            )
            && f.coverage.len() < f.files.len()
        {
            f.coverage.push(wire);
        }
    }

    /// Transfer once after the Main commit, before ack retires the host.
    pub fn take_local_coverage(&mut self) -> Option<LocalCoverage> {
        use crate::outcomes::Decision;
        let batch = self.outcomes.pending()?;
        let flight = self.flights.first_mut()?;
        if flight.coverage.is_empty() || batch.run.run_id != flight.run {
            return None;
        }
        // Also of a run that was cut after the file had ended: its result is
        // current, so no later run would give the record (032-1051).
        let keys = batch
            .files
            .iter()
            .filter(|f| f.remote.is_none() && f.decision == Decision::Accepted)
            .map(|f| (f.file.clone(), f.key.clone()))
            .collect();
        Some(LocalCoverage {
            wires: std::mem::take(&mut flight.coverage),
            keys,
        })
    }
}
