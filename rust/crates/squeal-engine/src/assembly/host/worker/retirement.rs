use super::*;

impl WorktreeEngine {
    pub(in crate::assembly) fn retire_hosts(&mut self) -> io::Result<()> {
        self.stop_probe();
        let mut result = Ok(());
        for (part, host) in self.hosts.drain(..).enumerate() {
            let mut worker = match host {
                Host::Pytest(w) | Host::Process(w) | Host::Container(w) => w,
                Host::Routed(h) => {
                    drop(h.tx);
                    h.worker
                }
                Host::Js(h) => {
                    let budget = self.reg.close_timeout;
                    // drain already reported this loss. The transport is
                    // terminal: sending Close again only repeats that error
                    // and schedules a second retry instead of recovery.
                    let lost = self.problem.is_some() && h.lost().is_some();
                    match Worker::start(move |_, _| {
                        if lost {
                            drop(h);
                            Ok(())
                        } else {
                            h.close(budget).map_err(io::Error::other)
                        }
                    }) {
                        Ok(w) => w,
                        Err(e) => {
                            result = Err(e);
                            continue;
                        }
                    }
                }
            };
            // A timed-out call may already have dropped its reply handle.
            // Tie cleanup to this dispatch, not to probes or other hosts.
            if let Some(f) = &self.flight
                && f.part == part
            {
                worker.writer = Some(f.logs.path.clone());
            }
            worker.stop();
            self.retiring.push(worker);
        }
        result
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
            .find(|w| w.writer.as_ref() == Some(&logs.path))
        else {
            return logs.cleanup();
        };
        let result = logs.retire();
        owner.logs = Some(logs);
        result
    }
    /// Stop with bounded cancel/close. An outstanding writer must be resolved separately.
    pub fn shutdown(mut self) -> io::Result<()> {
        let budget = self.reg.close_timeout;
        let start = std::time::Instant::now();
        self.remote.lookup.abort();
        if let Some(remote) = self.remote() {
            remote.begin_exit();
        }
        let cancel = self.cancel().and(self.retire_hosts());
        let logs = self
            .flight
            .filter(|_| self.outcomes.pending().is_none())
            .map(|f| f.logs);
        let closed = drain_workers(self.retiring, logs, budget.saturating_sub(start.elapsed()));
        self.remote
            .lookup
            .drain(budget.saturating_sub(start.elapsed()));
        let released = self
            .remote
            .handle
            .take()
            .map_or(Ok(()), |r| r.release().map_err(io::Error::other));
        cancel.and(closed).and(released)
    }
}

/// The reaper owns all handles and run logs even after the caller's single
/// close deadline. Container removal deliberately survives cancellation.
fn drain_workers(
    workers: Vec<Worker>,
    logs: Option<logs::RunLogs>,
    budget: Duration,
) -> io::Result<()> {
    if workers.is_empty() && logs.is_none() {
        return Ok(());
    }
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut result = Ok(());
        for mut worker in workers {
            result = result.and(worker.join());
        }
        if let Some(logs) = logs {
            result = result.and(logs.cleanup());
        }
        if let Err(mpsc::SendError(Err(error))) = tx.send(result) {
            eprintln!("late host cleanup failed: {error}");
        }
    });
    rx.recv_timeout(budget)
        .map_err(|e| io::Error::new(io::ErrorKind::TimedOut, format!("host shutdown: {e}")))?
}
