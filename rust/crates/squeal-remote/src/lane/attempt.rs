use super::*;
use proof::Inputs;
pub(super) enum AttemptOutcome {
    Finished(Tally),
    Cancelled,
    Timeout(Error, Value),
}
#[derive(Default)]
pub(super) struct Tally {
    pub parts: Vec<Value>,
    pub completed_refusals: Vec<Value>,
    pub coverage: Vec<RemoteRecord>,
    pub ignored: Vec<Value>,
    pub refused: Vec<Value>,
    pub deferred: Vec<Value>,
    pub remote_paths: Vec<JsString>,
    pub stayed: Vec<JsString>,
    pub ignored_paths: Vec<JsString>,
}
impl Lane {
    fn part(
        &self,
        snapshot: &compare::Snapshot,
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
        raw.insert("remote", &snapshot.label);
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
        if self.keyed() {
            report = remote_key::tag_report_core(&report, &snapshot.core)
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
    ) -> Result<AttemptOutcome> {
        let mut tally = Tally::default();
        let mut files = test_files.to_vec();
        let mut spent = 0;
        let mut resent = vec![];
        while !files.is_empty() {
            self.flush(h)?;
            // A sibling may compare again before this reply arrives. Tag the
            // result with the exact identity used by this attempt.
            let snapshot = self.compare(h, inputs.configs())?;
            let need = files
                .iter()
                .map(|f| (self.o.hooks.created_by_run)(f))
                .collect::<Vec<_>>();
            let mut asked = need.iter().flatten().cloned().collect::<Vec<_>>();
            asked.sort();
            asked.dedup();
            let Some((mut reply, sent)) =
                self.admitted(h, &files, run, &inputs.for_files(&files), &asked)?
            else {
                return Ok(AttemptOutcome::Cancelled);
            };
            // Run::wait returns an empty report when the wire deadline
            // expires. Keep that run's duration, never its empty proof.
            if let Err(e) = h.call(|_| Ok(())) {
                if reply["end"] == "timed-out" {
                    return Ok(AttemptOutcome::Timeout(e, reply["durationMs"].clone()));
                }
                return Err(e);
            }
            let ran = reply.get("refused").is_none();
            self.omit_computed(&mut reply, &sent);
            let split = self.split(&files, &inputs, &reply, &sent, &resent)?;
            if ran && !split.proven.is_empty() {
                self.part(&snapshot, &files, &need, &reply, &split.proven, &mut tally);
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
            // The test finished, even when its proof failed. A refusal
            // before admission, or a crash without completion, did not.
            if ran && reply["end"] == "completed" {
                tally.completed_refusals.extend(
                    split
                        .only_there
                        .iter()
                        .chain(&split.ignored)
                        .chain(&split.stayed)
                        .filter(|file| contains(list(&reply["completedFiles"]), file))
                        .cloned(),
                );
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
        Ok(AttemptOutcome::Finished(tally))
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
