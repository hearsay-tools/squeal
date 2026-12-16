//! Wait separately so a run can send cancellation while its reply is pending.
use super::*;
use crate::admission::{ask_for, remote_admission};
use squeal_wire::Cancel;
use std::sync::mpsc;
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
        let mut sent = [false; 2];
        loop {
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(result) => return result,
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("remote run waiter stopped".into());
                }
                _ => {}
            }
            for (i, (flag, which)) in [(&run.cancel, Cancel::Signal), (&run.stop, Cancel::Stop)]
                .into_iter()
                .enumerate()
            {
                if !sent[i] && (flag.load(Acquire) || (i == 1 && self.ending())) {
                    sent[i] = true;
                    let delivered = host.call(|h| h.cancel_id(id, which, None))?;
                    run.record_delivered(delivered);
                }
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
            let ask = ask_for(
                files,
                |file, n| self.o.local.tier_width(file, n),
                background,
                token.clone(),
            );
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
            if background || run.permits.is_some() {
                self.state.lock().unwrap().grant = Some(grant.width as usize)
            }
            let _git = self.o.share.as_ref().map(|m| m.git_lease());
            if run.abort_before_launch() || self.ending() {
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
