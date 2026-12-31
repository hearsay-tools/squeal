use super::outcome::*;
use super::*;
use attempt::Tally;
impl Lane {
    fn guard(&self, report: &Value) -> Vec<Value> {
        let bad = not_a_repository(report);
        if bad.is_empty() {
            return bad;
        }
        let mut s = self.state.lock().unwrap();
        for f in &bad {
            if !contains(&s.failed, f) {
                s.failed.push(f.clone())
            }
        }
        let mut paths = s
            .failed
            .iter()
            .filter_map(|f| f["path"].as_js_str().cloned())
            .collect::<Vec<_>>();
        drop(s);
        paths.sort();
        let more = if paths.len() > 5 {
            format!(", {} more", paths.len() - 5)
        } else {
            String::new()
        };
        let hint = if self.o.share.as_ref().is_some_and(|m| m.git_current()) {
            ""
        } else {
            "; add each to remote.needsRepository in squeal.config.json"
        };
        (self.o.note)(
            &format!(
                "remote {}: test files that failed on the remote as not a Git repository run here: {}{more}{hint}",
                self.target(),
                shown(&paths)
            ),
            "remote-lane:repository",
        );
        bad
    }
    pub(super) fn settle(&self, mut tally: Tally, run: &RunRequest) -> Result<Value> {
        let name = format!("remote {}", self.target());
        let mut report = match tally.parts.len() {
            0 => None,
            1 => tally.parts.pop(),
            _ => Some(merge_reports(
                &tally
                    .parts
                    .drain(..)
                    .map(|v| (name.as_str(), v))
                    .collect::<Vec<_>>(),
            )),
        };
        let local = self.when_lost() == WhenLost::Local;
        let count = tally.ignored.len();
        let mut here = 0;
        if count > 0 && !run.interrupted() && !self.ending() {
            if RemotePolicy::from(&(self.o.policy)()).refuse_ignored {
                tally.refused.append(&mut tally.ignored);
            } else {
                let result = self.local(&tally.ignored, run, "ignored")?;
                self.runs_here(&tally.ignored);
                if result["notRun"]["kind"] != "cancelled" || result.get("returned").is_some() {
                    here = count;
                    report = Some(match report {
                        None => result,
                        Some(part) => merge_reports(&[(&name, part), ("here", result)]),
                    });
                }
            }
        }
        // Even a cancelled tier can return proven completions. Never keep a
        // false Git failure or its coverage, even if fallback cannot start.
        let mut again = Vec::new();
        if let Some(part) = &mut report {
            again = self.guard(part);
            self.coverage(&tally.coverage, &again, run)?;
            if !again.is_empty() {
                *part = without_files(part, &again);
            }
        }
        if run.interrupted() || self.ending() {
            return Ok(report.unwrap_or_else(cancelled));
        }
        let reason = self.refusals(&tally, here, local);
        if !tally.deferred.is_empty() {
            let r = report.get_or_insert_with(empty);
            let mut withheld = list(&r["withheld"]).to_vec();
            withheld.extend(tally.deferred);
            set(r, "withheld", withheld)
        }
        // A reconnect cannot repair a proof of inputs read by a completed
        // run. Keep its reason, but do not report an outage or retry it.
        let completed = !tally.refused.is_empty()
            && tally
                .refused
                .iter()
                .all(|f| contains(&tally.completed_refusals, f));
        let refusal = || {
            let mut r = refused(self.target(), &reason);
            if completed {
                set(&mut r, "end", "completed");
                let mut why = r["notRun"].clone();
                set(&mut why, "proofRefused", true);
                set(&mut r, "notRun", why);
            }
            r
        };
        let Some(mut report) = report else {
            if run.interrupted() || self.ending() {
                return Ok(cancelled());
            }
            if !local && completed {
                return Ok(refusal());
            }
            return self.instead(
                &tally.refused,
                run,
                Some(Error::RemoteRefusal(reason.into())),
            );
        };
        if report.get("startupFailure").is_some() {
            again.extend(tally.refused);
            defer(&mut report, &again);
            return Ok(report);
        }

        if local {
            self.runs_here(&tally.refused);
            again.extend_from_slice(&tally.refused)
        }
        if !again.is_empty() {
            report = merge_reports(&[(&name, report), ("here", self.local(&again, run, "here")?)])
        }
        if !local && !tally.refused.is_empty() {
            if !completed {
                self.left(tally.refused.len());
            }
            add_reason(&mut report, &refusal());
        }
        Ok(report)
    }
    fn coverage(&self, records: &[RemoteRecord], again: &[Value], run: &RunRequest) -> Result<()> {
        for r in records {
            if !again.iter().any(|f| {
                f["project"].as_js_str() == Some(&r.test_file.project)
                    && f["path"].as_js_str() == Some(&r.test_file.path)
            }) {
                match crate::coverage::shared_of(r) {
                    Ok(record) => (self.o.hooks.coverage)(run.id()?, &r.test_file, record),
                    Err(e) => (self.o.log)(&format!("coverage: {}: {e}", r.test_file.path)),
                }
            }
        }
        Ok(())
    }
    fn refusals(&self, tally: &Tally, here: usize, local: bool) -> String {
        let then = if local { "ran it here" } else { "not run" };
        let count = tally.refused.len();
        let ignored = shown(&tally.ignored_paths);
        let mut status = vec![];
        let mut reasons = vec![];
        if here == 0 && !tally.ignored_paths.is_empty() {
            reasons.push(format!(
                "git-ignored input {ignored} exists locally and is not synced to remote"
            ));
        }
        if !tally.remote_paths.is_empty() {
            reasons.push(format!("input {} exists only on the remote, where no sync wrote it, so a resend cannot remove it; declare it in runtimeFiles when it is runtime state, or list its test files in remote.alwaysLocal",shown(&tally.remote_paths)))
        }
        if !tally.stayed.is_empty() {
            let stayed = shown(&tally.stayed);
            reasons.push(format!("its tree stayed different at {stayed}"));
            status.push(format!("refused a run whose tree stayed different at {stayed} after one resend; something on the remote rewrites them: list the test files that read them in remote.alwaysLocal; {then}"));
        } else if count > 0 && here == 0 && !tally.ignored_paths.is_empty() {
            let suffix = if local {
                ""
            } else {
                r#"; to run them: delete those outputs, list the test files in remote.alwaysLocal, set remote.ignoredInputs to "here", or set whenLost to "local""#
            };
            status.push(format!("refused {count} files whose git-ignored inputs are not synced to remote: {ignored}; {then}{suffix}"));
        } else if count > 0 {
            status.push(format!(
                "refused {count} files whose inputs exist only on the remote; {then}"
            ))
        }
        if here > 0 {
            status.push(format!(
                "ran {here} files here whose git-ignored inputs are not synced to remote: {ignored}"
            ))
        }
        if !status.is_empty() {
            self.status(&status.join("; "))
        }
        reasons.join("; ")
    }
}
