use super::*;

impl WorktreeEngine {
    pub(in crate::assembly) fn retire_hosts(&mut self) -> io::Result<()> {
        self.stop_probe();
        self.cache.clear();
        self.stop_attempts();
        // One that is at work is not kept after its run either.
        self.note_news();
        let mut result = self.close_beside().and(self.close_kept());
        for (part, host) in self.hosts.drain(..).enumerate() {
            if matches!(host, Host::Failed) {
                continue;
            }
            let own = |f: &&Flight| f.part == part && f.owned.is_none();
            let mut runs = self.flights.iter().filter(own);
            // A stalled closure still owns the adapter gate. Drop the
            // channel like a wire timeout instead of queueing Close behind it.
            // A rejected launch can lose a listing session without a global
            // problem. Do not send Close on an already failed transport.
            let abort = self.scan.stalled(part)
                || (self.problem.is_some() || runs.any(Flight::lost_or_not_started))
                    && !host.healthy();
            let mut worker = match retire(host, &self.reg, abort) {
                Ok(worker) => worker,
                Err(e) => {
                    result = Err(e);
                    continue;
                }
            };
            // A timed-out call may already have dropped its reply handle.
            // Tie cleanup to its dispatches, not to probes or other hosts.
            let runs = self.flights.iter().filter(own);
            worker.writers = runs.map(|f| f.logs.path.clone()).collect();
            worker.stop();
            self.retiring.push(worker);
        }
        result
    }
    pub(in crate::assembly) fn close_beside(&mut self) -> io::Result<()> {
        if let Some((_, host)) = self.parked_beside.take() {
            self.retire_pass(host, None)?;
        }
        Ok(())
    }
    pub(in crate::assembly) fn retire_pass(
        &mut self,
        host: Host,
        logs: Option<&logs::RunLogs>,
    ) -> io::Result<()> {
        let lost = !host.healthy();
        let mut worker = retire(host, &self.reg, lost)?;
        worker.writers = logs.iter().map(|l| l.path.clone()).collect();
        worker.stop();
        self.retiring.push(worker);
        Ok(())
    }
    /// The runner of `f` says that the run goes on: a global setup, a plugin or
    /// a worker that nothing ends. So its process ends, before another run
    /// starts (`schedule`). Its listing goes on with another session.
    pub(in crate::assembly) fn end_outlived(&mut self, f: &mut Flight) -> io::Result<()> {
        let host = match f.owned.take() {
            Some(host) => host,
            None => {
                let other = |o: &Flight| o.part == f.part && o.owned.is_none() && o.active();
                let Host::Js(old) = &self.hosts[f.part] else {
                    return Ok(());
                };
                let next = self.config.vitest_instance(&self.reg, f.part, old);
                let (Ok(next), false) = (next, self.flights.iter().any(other)) else {
                    self.restart_hosts(); // after the other run, if there is one
                    return Ok(());
                };
                self.replace_listing(f.part);
                self.reconcile();
                std::mem::replace(&mut self.hosts[f.part], next)
            }
        };
        let mut worker = retire(host, &self.reg, true)?;
        worker.writers = vec![f.logs.path.clone()];
        worker.runs = true;
        worker.stop();
        self.retiring.push(worker);
        Ok(())
    }
    /// The gap owns this worker: it delays that runner's retry, never another
    /// runner's start.
    pub(in crate::assembly) fn retire_failed(
        &mut self,
        host: Host,
        stalled: bool,
    ) -> io::Result<Worker> {
        let abort = stalled || !host.healthy();
        let mut worker = retire(host, &self.reg, abort)?;
        worker.stop();
        Ok(worker)
    }
    pub(in crate::assembly) fn reap_finished(&mut self) -> io::Result<()> {
        let mut result = Ok(());
        self.retiring.retain_mut(|w| {
            if !w.finished() {
                return true;
            }
            // is_finished also covers panic. Detach the finished handle;
            // only the shutdown thread may wait on a join.
            w.thread.take();
            if let Err(e) = w.collect() {
                result = Err(e);
            }
            false
        });
        result
    }
    pub(in crate::assembly) fn release_logs(&mut self, mut logs: logs::RunLogs) -> io::Result<()> {
        let Some(owner) = self
            .retiring
            .iter_mut()
            .find(|w| w.writers.contains(&logs.path))
        else {
            return logs.cleanup();
        };
        let result = logs.retire();
        owner.logs.push(logs);
        result
    }
    /// Stop with bounded cancel/close. An outstanding writer must be resolved separately.
    pub fn shutdown(self) -> io::Result<()> {
        self.shutdown_in_parts(&mut |_| ())
    }
    /// `done` hears each part at its end.
    pub fn shutdown_in_parts(mut self, done: &mut dyn FnMut(&str)) -> io::Result<()> {
        let budget = self.reg.close_timeout;
        let start = std::time::Instant::now();
        self.remote.lookup.abort();
        if let Some(remote) = self.remote() {
            remote.begin_exit();
        }
        let mut cancel = Ok(());
        for f in self.flights.iter_mut() {
            cancel =
                cancel.and(f.cancel(&mut self.hosts, self.now, self.reg.cancel_timeout(), false));
        }
        cancel = cancel.and(self.retire_hosts());
        let mut logs = Vec::new();
        for mut f in std::mem::take(&mut self.flights) {
            if let Some(host) = f.owned.take() {
                cancel = cancel.and(self.retire_pass(host, Some(&f.logs)));
            }
            if !self
                .outcomes
                .pending()
                .is_some_and(|b| b.run.run_id == f.run)
            {
                logs.push(f.logs);
            }
        }
        let closed = drain_workers(self.retiring, logs, budget.saturating_sub(start.elapsed()));
        self.remote
            .lookup
            .drain(budget.saturating_sub(start.elapsed()));
        done("ending its test processes");
        let released = self
            .remote
            .handle
            .take()
            .map_or(Ok(()), |r| r.release().map_err(io::Error::other));
        done("releasing its remote machine");
        cancel.and(closed).and(released)
    }
}

/// The reaper owns all handles and run logs even after the caller's single
/// close deadline. Container removal deliberately survives cancellation.
fn drain_workers(
    workers: Vec<Worker>,
    logs: Vec<logs::RunLogs>,
    budget: Duration,
) -> io::Result<()> {
    if workers.is_empty() && logs.is_empty() {
        return Ok(());
    }
    // A local JS host can use the whole close deadline for teardown. Only
    // then can the pump kill its group and wait until nothing is left.
    let budget = if workers.iter().any(|w| w.reap_group) {
        budget.saturating_add(squeal_wire::AFTER_CLOSE)
    } else {
        budget
    };
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut result = Ok(());
        for mut worker in workers {
            result = result.and(worker.join());
        }
        for logs in logs {
            result = result.and(logs.cleanup());
        }
        if let Err(mpsc::SendError(Err(error))) = tx.send(result) {
            eprintln!("late host cleanup failed: {error}");
        }
    });
    rx.recv_timeout(budget)
        .map_err(|e| io::Error::new(io::ErrorKind::TimedOut, format!("host shutdown: {e}")))?
}

fn retire(host: Host, reg: &Registration, abort: bool) -> io::Result<Worker> {
    match host {
        Host::Pytest(w) | Host::Process(w) | Host::Container(w) => Ok(w),
        Host::Failed => Worker::start(|_, _| Ok(())),
        Host::Routed(h) => {
            drop(h.tx);
            Ok(h.worker)
        }
        Host::Js(h) => {
            let budget = if abort {
                Duration::ZERO
            } else {
                reg.close_timeout
            };
            let log = reg.log_host.clone();
            let mut worker = Worker::start(move |_, _| {
                let ended = h.shutdown(budget).map_err(io::Error::other);
                match &ended {
                    Ok(None) => (),
                    Ok(Some(note)) => log(note),
                    Err(error) => log(&format!("stop: {error}")),
                }
                ended.map(drop)
            })?;
            worker.reap_group = true;
            Ok(worker)
        }
    }
}
