use super::*;

impl WorktreeEngine {
    pub(in crate::assembly) fn poll_run(
        &mut self,
        event: &mut impl FnMut(squeal_wire::Event),
    ) -> io::Result<bool> {
        let mut ended = false;
        let mut lost = None;
        let several = self.flights.len() > 1;
        for f in self
            .flights
            .iter_mut()
            .filter(|f| f.active() && f.unsent.is_none())
        {
            if f.environment.is_none() && f.recheck.is_none() {
                let run = f.run.clone();
                let (call, tier) = (f.call.as_ref().map(Run::id), f.tier.id);
                let (scheduler, inventory, ledger) =
                    (&mut self.scheduler, &self.inventory, &self.ledger);
                let mut drain = |host: &mut Host| {
                    host.drain(&mut self.events, &mut |ev| {
                        // An owned session's progress is still this tier's,
                        // never another call's (host/events.rs for the shared host). A
                        // guest's lane numbers its runs itself. The scheduler takes only
                        // a file of this tier.
                        if let squeal_wire::Event::FileEnded { run, test_file } = &ev
                            && call.is_some_and(|id| id.is_none_or(|id| id == *run))
                            && let Some(file) = TestFileRef::from_json(test_file)
                            && let Some(id) = inventory.id(ledger, &file)
                        {
                            scheduler.file_ended(self.now, tier, id);
                        }
                        if !matches!(&ev, squeal_wire::Event::Coverage(w) if w["runId"] != run.as_str()) {
                            event(ev)
                        }
                    })
                };
                let drained = f.owned.as_mut().map(&mut drain);
                f.more = matches!(drained, Some(Ok(true)));
                let advanced = match drained {
                    Some(Ok(true)) => continue,
                    Some(Err(e)) => Err(e),
                    _ if f.draining => {
                        f.draining = false;
                        Ok(true)
                    }
                    _ => f
                        .advance(self.now, &mut self.hosts, self.reg.cut_timeout())
                        .and_then(|done| {
                            // A reply may become visible between the first drain and poll.
                            // Its earlier frames must not be stranded in a retired pass.
                            if done
                                && let Some(h) = &mut f.owned
                                && drain(h)?
                            {
                                f.draining = true;
                                f.more = true;
                                return Ok(false);
                            }
                            Ok(done)
                        }),
                };
                match advanced {
                    Ok(false) => continue,
                    Ok(true) if f.routed => {
                        f.machines = remote::provenance(
                            f.report.as_mut().unwrap(),
                            &self.remote.inputs.lock().unwrap(),
                            &f.run,
                            &mut f.others,
                        )?;
                        self.outcomes.proven_placement(f.sequence, &f.machines);
                    }
                    Ok(true) => (),
                    // A guest's lane goes on after a run that failed there.
                    Err(e)
                        if f.owned.is_some()
                            || several && f.routed && self.hosts[f.part].healthy() =>
                    {
                        self.last_loss = Some(format!("{}: {e}", f.run));
                        f.lost(&self.hosts, &e.to_string());
                    }
                    Err(e) => {
                        lost = Some((f.part, e));
                        break;
                    }
                }
            }
            // A proof RPC is still part of the producing session. Do not
            // route a private pass failure through global host loss.
            if let Err(e) = f.poll_proof(&mut self.hosts, self.reg.call_timeout) {
                if f.owned.is_none() {
                    lost = Some((f.part, io::Error::other(e)));
                    break;
                }
                self.last_loss = Some(format!("{}: {e}", f.run));
                // No observed_env: finish withholds the completed files and
                // ack retires this pass rather than parking it for reuse.
            }
            if f.active() {
                continue;
            }
            let kept = f.clean() || f.stopped();
            if !kept || f.bar_all || f.needs_proof() && f.observed_env.is_none() {
                self.cache.remove(&f.part);
            } else if !f.clean()
                && let Some(part) = self.cache.get_mut(&f.part)
            {
                part.forget(&f.extended());
            }
            // Loss is not a terminal reply. Hold through retirement of
            // the broken host (the Flight drops its host before its slots).
            if !f.lost_or_not_started() {
                f.group_slots.clear();
            }
            // Its processes are gone: another file can have its place (032-602).
            if f.clean() && self.scheduler.answered(f.tier.id) {
                f.left_place = true;
                f.waits = f.passed();
                self.planner_wake = None;
            }
            f.keeps = f.weight();
            ended = true;
        }
        if let Some((part, e)) = lost
            && !self.lose_part(part, &e.to_string())
        {
            return Err(e);
        }
        // Only a terminal flight can own a staged write. Never rotate one
        // out when the other worker answers during discovery or writer retry.
        if self.flights.first().is_some_and(Flight::active)
            && let Some(n) = self.flights.iter().position(|f| !f.active() && !f.aside)
        {
            self.flights[..=n].rotate_right(1);
        }
        Ok(ended)
    }
}

impl Flight {
    // Submit or poll one phase. Clear a consumed call before decoding its
    // reply so a failed proof is terminal even during another writer's retry.
    fn poll_proof(&mut self, hosts: &mut [Host], timeout: Duration) -> Result<(), ClientError> {
        if let Some(call) = &mut self.environment {
            if let Some(reply) = call.try_take() {
                self.environment = None;
                self.observed_env = Some(reply?);
            }
        } else if let Some(call) = &mut self.recheck {
            let Some(reply) = call.try_take() else {
                return Ok(());
            };
            self.recheck = None;
            let drift = reply?;
            if drift.relist == Some(true) || !drift.recreated_projects.is_empty() {
                // Paired completions require observed_env. Leave unfinished
                // cut members alone, and bar other recreated tiers outright.
                if !self.needs_proof() {
                    self.bar_all = true;
                }
            } else if self.needs_proof()
                && let Host::Js(host) = self.owned.as_mut().unwrap_or_else(|| &mut hosts[self.part])
            {
                self.environment = Some(host.environment(timeout)?);
            }
        } else if (self.needs_proof()
            // Without a finished file it still decides whether the walks stand.
            && (!self.completions().is_empty() || self.stopped())
            || self.owned.is_none() && self.clean())
            && let Host::Js(host) = self.owned.as_mut().unwrap_or_else(|| &mut hosts[self.part])
        {
            self.recheck = host.recheck(timeout)?;
        }
        Ok(())
    }

    // A relist can also detach the warm batch before the edit launches.
    pub(super) fn needs_proof(&self) -> bool {
        self.paired_batch
            || self.detached
            || self.tier.kind == Kind::Batch && matches!(self.owned, Some(Host::Js(_)))
    }

    pub(super) fn completions(&self) -> &[Value] {
        self.valid_report()
            .and_then(|r| r["completedFiles"].as_array())
            .map_or(&[], Vec::as_slice)
    }

    pub(in crate::assembly) fn clean(&self) -> bool {
        let Completion::Report(r) = self.completion() else {
            return false;
        };
        let Some(files) = r["completedFiles"].as_array() else {
            return false;
        };
        if r["end"] != "completed"
            || files.len() != self.files.len()
            || r.get("failure") != Some(&Value::Null)
            || r.get("notRun").is_some()
            || r.get("startupFailure").is_some()
            || r.get("withheld")
                .is_some_and(|v| v.as_array().is_none_or(|a| !a.is_empty()))
        {
            return false;
        }
        // A count cannot distinguish an exact reply from duplicate or
        // foreign completions. The host can return files in any order.
        let mut selected: HashSet<_> = self.files.iter().collect();
        files
            .iter()
            .all(|v| TestFileRef::from_json(v).is_some_and(|file| selected.remove(&file)))
    }

    /// The files whose walks this run can have made longer in a way that its
    /// results need. One that a cut left unfinished has no result, and what it
    /// loads is as true as before the run: its next run reports the rest, and
    /// is not saved at a key without it (032-1076).
    pub(in crate::assembly) fn extended(&self) -> Vec<TestFileRef> {
        if !self.stopped() {
            return self.files.clone();
        }
        let done = self.completions().iter();
        done.filter_map(TestFileRef::from_json).collect()
    }

    /// A background run that gave way, and has ended or soon will.
    pub(in crate::assembly) fn gave_way(&self) -> bool {
        self.tier.kind == Kind::Backlog
            && self.cutting()
            && !self.timed_out
            && (self.active() || self.stopped())
    }

    /// It has ended, and well or by a cut: what it says can wait (032-1377). At its time
    /// limit it says something of its files.
    pub(in crate::assembly) fn can_wait(&self) -> bool {
        !self.active() && !self.timed_out && (self.clean() || self.stopped())
    }

    /// Cut, or at its time limit, and its runner told how it ended. That says
    /// nothing against what the files beside it load (032-777).
    fn stopped(&self) -> bool {
        let (Completion::TimedOut(Some(r)) | Completion::Cancelled(Some(r))) = self.completion()
        else {
            return false;
        };
        r["end"] != "crashed" && r.get("startupFailure").is_none() && !self.returned()
    }

    pub(in crate::assembly) fn empty_crash(&self) -> bool {
        matches!(self.completion(), Completion::Report(r) if r["end"] == "crashed"
            && r["completedFiles"].as_array().is_some_and(|files| files.is_empty()))
    }

    fn advance(&mut self, now: u64, hosts: &mut [Host], budget: Duration) -> io::Result<bool> {
        if self.poll(now, hosts)? {
            return Ok(true);
        }
        if self.tier.deadline.is_some_and(|d| d <= now) {
            self.cancel(hosts, now, budget, true)?;
        }
        Ok(false)
    }
}
