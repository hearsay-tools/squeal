//! Wait separately so a run can send cancellation while its reply is pending.
use super::*;
use crate::admission::{ask_for, remote_admission};
use squeal_wire::Cancel;
use std::sync::mpsc;
/// One attempt's ask, sized from one view of the local widths.
fn sized_ask(
    local: &dyn Adapter,
    files: &[Value],
    background: bool,
    token: JsString,
) -> crate::connect::AdmitAsk {
    let size = local.tier_sizer();
    ask_for(files, |file, n| size(file, n), background, token)
}
impl Lane {
    fn wait_run(
        &self,
        host: &Session,
        run: &RunRequest,
        job: crate::connect::Run,
    ) -> Result<Value> {
        let id = job.id();
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            let _ = tx.send(job.wait());
        });
        let mut signalled = false;
        let mut stopped = false;
        loop {
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("remote run waiter stopped".into());
                }
                _ => {}
            }
            if stopped {
                continue;
            }
            let requested = run.stop.load(Acquire);
            if requested || run.stopping() || self.ending() {
                let delivered = host.call(|h| h.cancel_stop_id(id))?;
                // Cleanup is not evidence that a per-run Stop was delivered.
                if requested {
                    run.record_delivered(delivered);
                }
                stopped = true;
            } else if !signalled && run.cancel.load(Acquire) {
                host.call(|h| h.cancel_id(id, Cancel::Signal, None))?;
                signalled = true;
            }
        }
    }
    pub(super) fn admitted(
        &self,
        h: &Arc<Session>,
        files: &[Value],
        run: &RunRequest,
        inputs: &[JsString],
        created: &[JsString],
    ) -> Result<Option<(Value, Object)>> {
        let background = run.options["background"].as_bool() == Some(true);
        let wait = AdmissionWait {
            cancel: run.cancel.clone(),
            stop: run.stop.clone(),
            shutdown: run.shutdown.clone(),
            exit: self
                .o
                .share
                .as_ref()
                .map_or_else(|| self.closed.clone(), |s| s.exit_signal()),
            every: self.o.admit_every,
            log: self.o.log.clone(),
        };
        for _ in 0..3 {
            let mut token = run.id()?.clone();
            token.push_str(&format!(":{}", self.attempt.fetch_add(1, Relaxed) + 1));
            let ask = sized_ask(&*self.o.local, files, background, token.clone());
            if let Some(permits) = &run.permits {
                permits.away()
            }
            let session = h.clone();
            let admit = Arc::new(move |ask: &crate::connect::AdmitAsk| {
                session.call(|host| host.admit(ask))
            });
            let granted = remote_admission(admit, ask, &wait).map_err(|e| Error::Lost {
                reason: e.to_string().into(),
                timed_out: false,
            })?;
            let Some(grant) = granted else {
                run.abort_before_launch();
                return Ok(None);
            };
            let sizes = run.permits.as_ref().is_some_and(|p| p.sizes_remote_grant());
            if background || sizes {
                self.state.lock().unwrap().grant = Some(grant.width as usize)
            }
            let _git = self.o.share.as_ref().map(|m| m.git_lease());
            if self.abort_launch(run) {
                return Ok(None);
            }
            let expected = self.blobs(inputs);
            let mut options = without(&run.options, &["permits", "createdByRun"]);
            options.insert("workers", grant.width);
            options.insert("expected", expected.clone());
            options.insert("admitted", true);
            options.insert("admitToken", token);
            if !created.is_empty() {
                options.insert("createdByRun", created)
            }
            let job = h.call(|host| host.run(files.into(), options.into(), &run.logs))?;
            grant.submitted();
            let reply = self.wait_run(h, run, job)?;
            if reply["unadmitted"].as_bool() != Some(true) {
                return Ok(Some((reply, expected)));
            }
            (self.o.log)("its machine's grant went back before the run came; asking again");
        }
        Err(Error::Lost {
            reason: "its machine's grant went back before the run came, 3 times".into(),
            timed_out: false,
        })
    }
}

#[cfg(test)]
#[path = "sizing_tests.rs"]
mod sizing_tests;
