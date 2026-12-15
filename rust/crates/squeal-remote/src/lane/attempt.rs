use super::*;
use crate::admission::{ask_for, remote_admission};
use proof::Inputs;
use squeal_wire::Cancel;
use std::sync::mpsc;
#[derive(Default)]
pub(super) struct Tally {
    pub parts: Vec<Value>,
    pub coverage: Vec<RemoteRecord>,
    pub ignored: Vec<Value>,
    pub refused: Vec<Value>,
    pub deferred: Vec<Value>,
    pub remote_paths: Vec<JsString>,
    pub stayed: Vec<JsString>,
    pub ignored_paths: Vec<JsString>,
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
        let mut sent = [false; 2];
        loop {
            match rx.recv_timeout(Duration::from_millis(10)) {
                Ok(result) => return host.call(|_| result),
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
                    host.call(|h| h.cancel_id(id, which, None))?;
                }
            }
        }
    }
    fn admitted(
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
                return Ok(None);
            };
            if background || run.permits.is_some() {
                self.state.lock().unwrap().grant = Some(grant.width as usize)
            }
            let _git = self.o.share.as_ref().map(|m| m.git_lease());
            if self.ending() || run.cancelled() {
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
    fn part(
        &self,
        h: &Session,
        files: &[Value],
        need: &[Vec<JsString>],
        reply: &Value,
        keep: &[Value],
        tally: &mut Tally,
    ) {
        let mut raw = without(
            reply,
            &[
                "refused",
                "proof",
                "unadmitted",
                "coverage",
                "unmadeRuntime",
                "unsynced",
            ],
        );
        let label = self
            .o
            .share
            .as_ref()
            .and_then(|s| s.current())
            .map(|m| m.id);
        raw.insert("remote", label.as_deref().unwrap_or(self.target()));
        let runtime = proof::runtime(reply, files, need);
        if !runtime.is_empty() {
            raw.insert("remoteRuntimeUnmade", runtime)
        }
        let gone = files
            .iter()
            .filter(|f| !contains(keep, f))
            .cloned()
            .collect::<Vec<_>>();
        let mut report = without_files(&raw.into(), &gone);
        if self.keyed()
            && let Some(core) = h.core.lock().unwrap().as_ref()
        {
            report = remote_key::tag_report_core(&report, core)
        }
        tally.parts.push(report);
        for r in list(&reply["coverage"]) {
            if contains(keep, &r["testFile"]) {
                match RemoteRecord::from_json(r) {
                    Ok(record) => tally.coverage.push(record),
                    Err(e) => (self.o.log)(&format!("coverage: {e}")),
                }
            }
        }
    }
    pub(super) fn attempts(
        &self,
        h: &Arc<Session>,
        test_files: &[Value],
        run: &RunRequest,
        inputs: Inputs,
    ) -> Result<Option<Tally>> {
        let mut tally = Tally::default();
        let mut files = test_files.to_vec();
        let mut spent = 0;
        let mut resent = vec![];
        while !files.is_empty() {
            self.flush(h)?;
            self.compare(h)?;
            let need = files
                .iter()
                .map(|f| (self.o.hooks.created_by_run)(f))
                .collect::<Vec<_>>();
            let mut asked = need.iter().flatten().cloned().collect::<Vec<_>>();
            asked.sort();
            asked.dedup();
            let Some((reply, sent)) =
                self.admitted(h, &files, run, &inputs.for_files(&files), &asked)?
            else {
                return Ok(None);
            };
            let ran = reply.get("refused").is_none();
            let split = self.split(&files, &inputs, &reply, &sent, &resent)?;
            if ran && !split.proven.is_empty() {
                self.part(h, &files, &need, &reply, &split.proven, &mut tally);
            }
            let failed = tally
                .parts
                .last()
                .is_some_and(|p| p.get("startupFailure").is_some());
            if ran
                || !split.sync.is_empty()
                || (split.ignored.is_empty() && split.only_there.is_empty())
            {
                spent += 1;
            }
            if !split.sync.is_empty() {
                let then = if spent >= 2 || failed {
                    "the next run sends it"
                } else {
                    "sending again"
                };
                (self.o.log)(&format!(
                    "remote {}: tree differs at {}; {then}",
                    self.target(),
                    shown(&split.sync)
                ));
                self.resend(&split.sync);
                resent.extend(split.sync);
            }
            if failed {
                let later = files
                    .iter()
                    .filter(|f| !contains(&split.proven, f))
                    .cloned()
                    .collect::<Vec<_>>();
                let last = tally.parts.last_mut().unwrap();
                defer(last, &later);
                defer(last, &tally.ignored);
                defer(last, &tally.refused);
                tally.ignored.clear();
                tally.refused.clear();
                break;
            }
            tally.refused.extend(split.only_there);
            tally.remote_paths.extend(split.remote_paths);
            tally.ignored.extend(split.ignored);
            tally.ignored_paths.extend(split.local_paths);
            tally.refused.extend(split.stayed);
            tally.stayed.extend(split.persisted);
            if spent >= 2 {
                tally.deferred.extend(split.retry);
                break;
            }
            files = split.retry;
        }
        if !tally.parts.is_empty() {
            self.proven(h, inputs.for_files(test_files).len());
        }
        Ok(Some(tally))
    }
    fn proven(&self, h: &Arc<Session>, count: usize) {
        let mut s = self.state.lock().unwrap();
        if !s.session.as_ref().is_some_and(|ours| Arc::ptr_eq(h, ours)) {
            return;
        }
        s.failures = 0;
        s.not_run = 0;
        let first = s.report.proven_at.is_none();
        let at = *s.report.proven_at.get_or_insert_with(|| (self.o.now)());
        drop(s);
        (self.o.log)(&format!(
            "remote {}: run proven over {count} paths",
            self.target()
        ));
        if first {
            let target = self.target();
            let status = if let Some(machine) = self.report().machine {
                format!("remote {target} ({machine}); results keyed to remote environment")
            } else {
                format!(
                    "remote {target}: {} runs of {} go there",
                    tiers_text(&self.o.config.lanes),
                    self.o.runner
                )
            };
            let stamp = squeal_zone::iso::iso_string(at as f64).unwrap_or_default();
            (self.o.note)(
                &format!("{status}; proven at {stamp} (blob ids equal before and after)"),
                "remote-lane",
            )
        }
    }
}
