use super::*;

impl WorktreeEngine {
    pub(in crate::assembly) fn poll_run(
        &mut self,
        event: &mut impl FnMut(squeal_wire::Event),
    ) -> io::Result<bool> {
        let mut ended = false;
        for f in self
            .flight
            .iter_mut()
            .chain(&mut self.sibling)
            .filter(|f| f.active())
        {
            if let Some(call) = &mut f.environment {
                let Some(reply) = call.try_take() else {
                    continue;
                };
                f.environment = None;
                f.observed_env = Some(reply.map_err(io::Error::other)?);
                ended = true;
                continue;
            }
            if let Some(call) = &mut f.recheck {
                let Some(reply) = call.try_take() else {
                    continue;
                };
                f.recheck = None;
                let drift = reply.map_err(io::Error::other)?;
                if drift.relist == Some(true) || !drift.recreated_projects.is_empty() {
                    self.cache.remove(&f.part);
                    // A recreated pass cannot lend its old report to the
                    // replacement, even if discovery returns the same keys.
                    // For paired runs the missing proof bars just completed
                    // files. Unfinished members keep their cut decisions.
                    if !f.needs_proof() {
                        f.bar_all = true;
                    }
                } else if f.needs_proof()
                    && let Host::Js(host) =
                        f.owned.as_mut().unwrap_or_else(|| &mut self.hosts[f.part])
                {
                    f.environment = Some(
                        host.environment(self.reg.call_timeout)
                            .map_err(io::Error::other)?,
                    );
                    continue;
                }
                ended = true;
                continue;
            }
            let run = f.run.clone();
            let mut drain = |host: &mut Host| {
                host.drain(&mut self.events, &mut |ev| {
                    if !matches!(&ev, squeal_wire::Event::Coverage(w) if w["runId"] != run.as_str())
                    {
                        event(ev)
                    }
                })
            };
            let advanced = match f.owned.as_mut().map(&mut drain) {
                Some(Ok(true)) => continue,
                Some(Err(e)) => Err(e),
                _ if f.draining => {
                    f.draining = false;
                    Ok(true)
                }
                _ => f
                    .advance(self.now, &mut self.hosts, self.reg.close_timeout)
                    .and_then(|done| {
                        // A reply may become visible between the first drain and poll.
                        // Its earlier frames must not be stranded in a retired pass.
                        if done
                            && let Some(h) = &mut f.owned
                            && drain(h)?
                        {
                            f.draining = true;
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
                Err(e) if f.owned.is_some() => {
                    self.last_loss = Some(format!("{}: {e}", f.run));
                    f.lost(&self.hosts);
                }
                Err(e) => return Err(e),
            }
            // The live adapter can drop its instance or change coverage
            // without any corresponding filesystem or settings change.
            let clean = f.clean();
            if !clean {
                self.cache.remove(&f.part);
            }
            if (clean && f.owned.is_none() || f.needs_proof() && !f.completions().is_empty())
                && let Host::Js(host) = f.owned.as_mut().unwrap_or_else(|| &mut self.hosts[f.part])
            {
                f.recheck = host
                    .recheck(self.reg.call_timeout)
                    .map_err(io::Error::other)?;
                if f.recheck.is_some() {
                    continue;
                }
            }
            ended = true;
        }
        // Only a terminal flight can own a staged write. Never rotate one
        // out when the other worker answers during discovery or writer retry.
        if self.flight.as_ref().is_some_and(Flight::active)
            && self.sibling.as_ref().is_some_and(|f| !f.active())
        {
            std::mem::swap(&mut self.flight, &mut self.sibling);
        }
        Ok(ended)
    }
}

impl Flight {
    // A relist can also detach the warm batch before the edit launches.
    pub(super) fn needs_proof(&self) -> bool {
        self.paired_batch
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
