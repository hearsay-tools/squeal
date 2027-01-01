use super::*;
pub(in crate::assembly) struct Flight {
    pub warmup: Option<String>,
    pub unsent: Option<(Value, Duration)>,
    pub started_at: Option<i64>,
    pub tier_load: Option<f64>,
    pub tier: Tier,
    pub epoch: u64,
    pub withdrawals: u64,
    pub beside: bool,
    /// Both halves retain this flag through ack, independent of slot order.
    pub paired_batch: bool,
    pub owned: Option<Host>,
    /// `WorktreeEngine::news` as its own session started.
    pub news: u64,
    /// It started `owned` itself, so its global setup ran for it.
    pub fresh: bool,
    /// The listing replaced this pass's session mid-run (drive). Its own
    /// session must still prove its environment before any completion counts.
    pub detached: bool,
    /// The scan under way began after this run ended.
    pub covered: bool,
    /// Such a scan has been compared with the publication, at this epoch and
    /// withdrawal: it answers for every run it covers, not only for one.
    pub proven: Option<(u64, u64)>,
    pub files: Vec<TestFileRef>,
    pub run: String,
    pub coverage: Vec<Value>,
    pub(super) draining: bool,
    /// Its own session has more events than one step takes.
    pub(in crate::assembly) more: bool,
    pub(super) recheck: Option<squeal_wire::runner::Pending<squeal_wire::runner::Invalidation>>,
    pub(super) environment:
        Option<squeal_wire::runner::Pending<Vec<squeal_wire::runner::Environment>>>,
    pub observed_env: Option<Vec<squeal_wire::runner::Environment>>,
    pub selection: Option<std::sync::Arc<str>>,
    /// The local selection that a routed native run came back to.
    pub(super) ran: Option<std::sync::Arc<str>>,
    pub logs: logs::RunLogs,
    pub(in crate::assembly) sequence: u64,
    pub(in crate::assembly) part: usize,
    pub(in crate::assembly) call: Option<Run>,
    pub(super) cut: Option<Cut>,
    pub(super) timed_out: bool,
    pub(super) not_started: bool,
    /// What it finished is run again: it waited for too many listings.
    pub(in crate::assembly) given_up: bool,
    /// An edit cut it, and it waits for the whole listing (`first/aside.rs`).
    pub(in crate::assembly) aside: bool,
    /// Listings that began while it did.
    pub(in crate::assembly) waited: u8,
    /// It ended well, and lets edits go first until then (`first/aside.rs`).
    pub(in crate::assembly) yields_until: Option<u64>,
    pub remote: Option<String>,
    pub routed: bool,
    pub(super) machines: HashMap<TestFileRef, String>,
    pub others: crate::keying::Others,
    pub report: Option<Value>,
    /// Why the run was lost, if it was.
    pub loss: Option<String>,
    /// What the kernel had ended for lack of memory as this run began.
    pub ended: Option<u64>,
    pub learned: Option<Value>,
    /// What stood in this worktree as the run was sent. None: unknown, so
    /// nothing the run wrote can be told from an input. A guest's tree is.
    pub launch: Option<crate::listing::Launch>,
    pub barred: HashSet<FileId>,
    /// Only what the run can have written itself moved their keys (`by_run.rs`).
    pub by_run: HashSet<FileId>,
    /// A local run may still count if only its preloaded settings moved.
    pub env: HashMap<FileId, HashSet<PathId>>,
    /// Linked folders that moved since it was sent (032-613).
    pub moved: folders::Moved,
    /// Those that refused runs before, while it can write there.
    pub open: crate::install::Open,
    pub before: crate::install::Before,
    pub bar_all: bool,
    /// An edit moved the keys of all its files.
    pub overtaken: bool,
    /// It ran in a slot and ended cleanly, or was set aside, so its place in
    /// the pool is free before the save. Known here and not only by the
    /// scheduler: settings that change replace that one meanwhile (032-602).
    pub left_place: bool,
    /// It ended well and can wait for others (`gather.rs`).
    pub waits: bool,
    /// How many bytes it keeps from its end to its save.
    pub keeps: usize,
    /// Shared capacity for the whole run, through cancellation and host loss.
    pub(super) group_slots: Vec<Box<dyn Send>>,
}
/// Most cut runs end within 1.7 s, also on a slow machine (032-1076).
const CUT_ENDS_MS: u64 = 2_000;

pub(super) struct Cut {
    cause: CancelCause,
    since: u64,
    deadline: u64,
    delivery: Option<CancelDelivery>,
    delivered: bool,
}

impl Cut {
    fn interrupted(&self, report: &Value, selected: usize) -> bool {
        // A crash must stay a crash. Likewise a cancel can race the last
        // whole file, particularly during step-down's grace.
        self.delivered
            && report["end"] == "completed"
            && report["completedFiles"]
                .as_array()
                .is_some_and(|files| files.len() < selected)
    }
}

impl WorktreeEngine {
    /// Stop the whole worktree for a command hold. The owner keeps stepping
    /// until both flights drain, so submit both even if the first fails.
    pub fn cancel(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        for f in self.flights.iter_mut() {
            result =
                result.and(f.cancel(&mut self.hosts, self.now, self.reg.cancel_timeout(), false));
        }
        result
    }

    /// Cancel the runs for good. The engine then only saves what they had
    /// finished. An edit's run would start even without a place, and nobody
    /// is left to claim its keys and send it (032-789).
    pub fn stop_runs(&mut self) -> io::Result<()> {
        self.stopping = true;
        self.cancel()
    }

    /// A run that goes on, or one that ended with files whose results wait to
    /// be saved. A run whose results cannot count is neither, as every run
    /// whose temporary folder was deleted (032-713).
    pub fn has_unsaved_runs(&self) -> bool {
        let counts = |f: &&Flight| !f.bar_all && !f.lost_or_not_started();
        !self.temp_deleted()
            && (self.flights.iter().filter(counts))
                .any(|f| f.active() || !f.completions().is_empty())
    }

    /// True means a first request was submitted, not that it interrupted the
    /// adapter. Keep stepping to obtain the terminal ResultBatch. Targets
    /// the foreground edit when both slots are occupied.
    pub fn cancel_with(&mut self, cause: CancelCause) -> io::Result<bool> {
        let Some(id) = self
            .flights
            .iter()
            .max_by_key(|f| (!f.aside, f.beside))
            .map(|f| f.tier.id)
        else {
            return Ok(false);
        };
        self.cancel_tier(id, cause)
    }

    /// Address a specific live tier, even while the other awaits its write.
    pub fn cancel_tier(
        &mut self,
        id: squeal_scheduler::RunId,
        cause: CancelCause,
    ) -> io::Result<bool> {
        let Some(f) = self.flights.iter_mut().find(|f| f.tier.id == id) else {
            return Ok(false);
        };
        let budget = self.reg.grace(cause);
        f.request(&mut self.hosts, self.now, budget, cause, cause)
    }
}

impl Flight {
    /// Of a file that ran `remote`, or here.
    pub fn settled(&self, remote: bool) -> plan::Settled {
        plan::Settled {
            sent: self.selection.clone(),
            ran: self.ran.clone().filter(|_| !remote),
        }
    }
    pub fn beside_batch(&self) -> bool {
        self.beside && self.paired_batch
    }
    /// A second look at a failure that should end within a second. The edit's
    /// run waits for that, which is less than a new Jest worker takes, and the
    /// barred result counts for nothing (032-981). One that goes on is no more.
    pub fn looks_and_ends_soon(&self, scheduler: &Scheduler, now: u64) -> bool {
        let mut files = self.tier.files.iter();
        !self.routed
            && (self.tier.estimated_end - now as f64).abs() <= 1_000.
            && files.all(|id| (scheduler.selected(self.tier.id, *id)).is_some_and(|w| w.second))
    }
    /// Its lane tells when it has answered, and nothing else of it is due. The
    /// events of a run there wait in a queue without a limit. The one of a
    /// local runner has a limit, and its host is lost when it is full.
    pub fn rings(&self) -> bool {
        self.routed
            && !self.cutting()
            && self.unsent.is_none()
            && self.environment.is_none()
            && self.recheck.is_none()
    }
    pub fn cutting(&self) -> bool {
        self.cut.is_some()
    }
    /// Its end begins every listing anew that began before it. One that does
    /// not end soon holds up nobody.
    pub fn cut_ends_soon(&self, now: u64) -> bool {
        let soon = |cut: &Cut| now < cut.since.saturating_add(CUT_ENDS_MS);
        self.cut.as_ref().is_some_and(soon)
    }
    pub fn delivered(&self) -> Option<CancelCause> {
        self.cut
            .as_ref()
            .filter(|cut| cut.delivered)
            .map(|cut| cut.cause)
    }
    /// A cut can still reach this run: a request not yet sent, or a live
    /// call not yet cut. Draining and proof phases after the reply cannot.
    pub fn cuttable(&self) -> bool {
        self.unsent.is_some() || self.call.is_some() && self.cut.is_none()
    }
    /// Its key moved during the run, whoever did it.
    pub fn moved_key(&self, id: FileId) -> bool {
        self.barred.contains(&id) || self.by_run.contains(&id)
    }
    pub fn active(&self) -> bool {
        self.unsent.is_some()
            || self.draining
            || self.environment.is_some()
            || self.recheck.is_some()
            || self.call.is_some()
            || self.cut.as_ref().is_some_and(|c| c.delivery.is_some())
    }
    fn request(
        &mut self,
        hosts: &mut [Host],
        now: u64,
        budget: Duration,
        cause: CancelCause,
        why: CancelCause,
    ) -> io::Result<bool> {
        if self.unsent.is_some() {
            self.bar_all = true;
            return Ok(true);
        }
        let Some(call) = &self.call else {
            return Ok(false);
        };
        let deadline = now.saturating_add(budget.as_millis() as u64);
        let host = self.owned.as_mut().unwrap_or_else(|| &mut hosts[self.part]);
        if let Host::Routed(r) = &*host {
            r.limit(&self.run, budget, why);
        }
        if let Some(cut) = &mut self.cut {
            // A stop does not wait for as long as the cut before it may.
            cut.deadline = cut.deadline.min(deadline);
            return Ok(false);
        }
        let delivery = call.cancel(host, cause, budget)?;
        self.cut = Some(Cut {
            cause,
            since: now,
            deadline,
            // Only a direct native worker receives the cut synchronously.
            delivered: delivery.is_none() && !self.routed,
            delivery,
        });
        Ok(true)
    }
    pub fn cancel(
        &mut self,
        hosts: &mut [Host],
        now: u64,
        budget: Duration,
        timeout: bool,
    ) -> io::Result<()> {
        if self.request(hosts, now, budget, CancelCause::Stop, CancelCause::Stop)? {
            self.timed_out = timeout;
        }
        Ok(())
    }

    /// A scheduler's policy cut (032-354): signal only, with its own reason. A
    /// guest's lane knows one hard stop, and only its run here hears the reason.
    pub fn cut(
        &mut self,
        hosts: &mut [Host],
        now: u64,
        budget: Duration,
        cause: CancelCause,
    ) -> io::Result<()> {
        let signal = if self.routed {
            CancelCause::Stop
        } else {
            cause
        };
        self.request(hosts, now, budget, signal, cause).map(drop)
    }

    /// Terminal evidence and cancellation receipts have independent lifetimes.
    /// Drain the run first even on an overdue wake or a failed receipt.
    pub(super) fn poll(&mut self, now: u64, hosts: &[Host]) -> io::Result<bool> {
        if let Some(reply) = self.call.as_mut().and_then(Run::try_take) {
            self.call = None;
            self.report = Some(reply.map_err(|e| {
                self.timed_out |= matches!(
                    e,
                    ClientError::Lost {
                        timed_out: true,
                        ..
                    }
                );
                io::Error::other(e)
            })?);
            if let Host::Routed(r) = self.owned.as_ref().unwrap_or_else(|| &hosts[self.part]) {
                self.ran = r.ran(&self.run);
                // Release the raw fallback even without a cut. A routed stop
                // flag alone does not prove delivery to the local JS adapter.
                let delivery = r.handoff(&self.run);
                if let (Some(cut), Some(delivered)) = (&mut self.cut, delivery) {
                    cut.delivered = delivered;
                }
            }
        }
        if let Some(cut) = &mut self.cut {
            if let Some(answer) = cut.delivery.as_mut().and_then(CancelDelivery::try_take) {
                cut.delivered = answer.map_err(io::Error::other)?;
                cut.delivery = None;
            }
            let runs = self.call.as_ref().is_some_and(|c| !c.answered());
            if now >= cut.deadline && (runs || cut.delivery.is_some()) {
                return Err(io::Error::other(
                    "run or receipt exceeded cancellation grace",
                ));
            }
        }
        Ok(!self.active())
    }
    pub fn lost(&mut self, hosts: &[Host], why: &str) {
        // drain() can observe transport loss before poll() gets a turn. A
        // queued reply still belongs to this run, but cannot lift the fence.
        if let Some(Ok(report)) = self.call.as_mut().and_then(Run::try_take) {
            self.report = Some(report);
        }
        if let Some(Host::Routed(r)) = self.owned.as_ref().or_else(|| hosts.get(self.part)) {
            if let Some(report) = r.retire(&self.run) {
                self.report.get_or_insert(report);
            }
            // Loss skips remote::provenance. As on normal handoff, the
            // lane's internal key overrides are not part of the kit reply.
            if let Some(Value::Object(report)) = &mut self.report
                && (report.get("executedCore").is_some() || report.get("fileCores").is_some())
            {
                *report = report
                    .iter()
                    .filter(|(k, _)| *k != "executedCore" && *k != "fileCores")
                    .map(|(k, v)| (k, v.clone()))
                    .collect();
            }
        }
        self.bar_all = true;
        self.call = None;
        self.cut = None;
        self.draining = false;
        self.more = false;
        self.environment = None;
        self.recheck = None;
        self.unsent = None;
        self.loss.get_or_insert_with(|| gap::reason(why));
    }
    pub fn lost_or_not_started(&self) -> bool {
        self.loss.is_some() || self.not_started
    }
    /// Retain the raw reply through ack, not as publication or planning input.
    pub(in crate::assembly) fn valid_report(&self) -> Option<&Value> {
        self.report.as_ref().filter(|_| self.loss.is_none())
    }
    /// See `Selection::saw_head`: the report names looks as `unheld`.
    pub(super) fn looked_in_vain(&self, file: &TestFileRef) -> bool {
        let rows = self.valid_report().and_then(|r| r["observed"].as_array());
        rows.into_iter().flatten().any(|row| {
            row["gitLook"].get("unheld").is_some()
                && TestFileRef::from_json(&row["testFile"]).as_ref() == Some(file)
        })
    }
    /// Its runner said that it goes on, and is still there.
    pub(super) fn outlived(&self) -> bool {
        !self.routed && self.report.as_ref().is_some_and(outlived)
    }
    /// Files that the remote machine did not run are queued again to run here.
    pub(super) fn returned(&self) -> bool {
        self.valid_report()
            .is_some_and(|r| r.get("returned").is_some())
    }
    pub(super) fn completion(&self) -> Completion<'_> {
        if self.not_started {
            Completion::NotStarted
        } else if self.given_up {
            Completion::Cancelled(None)
        } else if self.timed_out {
            Completion::TimedOut(self.valid_report())
        } else {
            match self.valid_report() {
                None => Completion::Lost,
                Some(report)
                    if self.returned()
                        || self
                            .cut
                            .as_ref()
                            .is_some_and(|cut| cut.interrupted(report, self.tier.files.len())) =>
                {
                    Completion::Cancelled(Some(report))
                }
                Some(report) => Completion::Report(report),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use squeal_json::array;

    #[test]
    fn only_a_delivered_cut_and_incomplete_clean_report_count() {
        let mut cut = Cut {
            cause: CancelCause::Stop,
            since: 0,
            deadline: 0,
            delivery: None,
            delivered: false,
        };
        let partial = object! {"end"=>"completed", "completedFiles"=>array!["first"]};
        assert!(!cut.interrupted(&partial, 2));
        cut.delivered = true;
        assert!(cut.interrupted(&partial, 2));
        assert!(!cut.interrupted(&partial, 1));
        for end in ["crashed", "timed-out"] {
            assert!(!cut.interrupted(&object! {"end"=>end, "completedFiles"=>array![]}, 1));
        }
    }
}
