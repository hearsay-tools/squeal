use super::*;
use crate::commands_there::CommandRoute;
use attempt::Tally;
use squeal_policy::InputMatcher;

impl Lane {
    pub(super) fn commands(&self, p: &RemotePolicy) -> CommandRoute {
        let mut s = self.state.lock().unwrap();
        let route = command_route(&p.commands, s.commands.as_deref(), self.target());
        let changed = route.text != s.said;
        s.said.clone_from(&route.text);
        drop(s);
        if changed {
            let line = route
                .text
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_else(|| {
                    format!(
                        "{} has every command requires.commands names for its test files",
                        self.target()
                    )
                });
            (self.o.note)(&line, "remote-lane:commands")
        }
        route
    }
    fn split_route(&self, files: &[Value], p: &RemotePolicy) -> (Vec<Value>, Vec<Value>) {
        let commands = self.commands(p);
        let lacking = InputMatcher::new(&commands.globs).expect("settled command globs");
        let git = self.o.share.as_ref().is_some_and(|s| s.git_current());
        let state = self.state.lock().unwrap();
        files.iter().cloned().partition(|f| {
            let Some(path) = f["path"].as_js_str() else {
                return true;
            };
            let units = path.units().collect::<Vec<_>>();
            contains(&state.failed, f)
                || p.always_local.matches_units(&units)
                || lacking.matches_units(&units)
                || (!git && p.needs_repository.matches_units(&units))
        })
    }
    pub fn runs_remotely(&self, tier: RemoteTier, file: &Value) -> bool {
        !self.ending()
            && self.o.config.lanes.contains(&tier)
            && (self.report().state == LaneState::Ready || self.when_lost() == WhenLost::NotRun)
            && !self
                .split_route(
                    std::slice::from_ref(file),
                    &RemotePolicy::from(&(self.o.policy)()),
                )
                .1
                .is_empty()
    }
    pub(super) fn local(&self, files: &[Value], run: &RunRequest, dir: &str) -> Result<Value> {
        if self.ending() || run.cancelled() {
            return Ok(cancelled());
        }
        let mut request = run.clone();
        if let Some(permits) = request.permits.take() {
            let Some(width) = permits.back(run) else {
                return Ok(cancelled());
            };
            set(&mut request.options, "workers", width as f64)
        }
        if !dir.is_empty() {
            request.logs.push(dir);
            set(
                &mut request.options,
                "logDir",
                request.logs.to_str().ok_or("invalid log directory")?,
            );
        }
        if self.ending() || run.cancelled() {
            return Ok(cancelled());
        }
        self.state.lock().unwrap().opened = true;
        let report = self.o.here.run(files, &request)?;
        Ok(if self.keyed() {
            remote_key::tag_report_core(&report, &self.local_core())
        } else {
            report
        })
    }
    pub fn run(self: &Arc<Self>, files: &[Value], run: &RunRequest) -> Result<Value> {
        let _activity = self.begin(true);
        if self.ending() || run.cancelled() {
            return Ok(cancelled());
        }
        if files.is_empty() || !self.o.config.lanes.contains(&remote_tier_of(&run.options)) {
            return self.local(files, run, "");
        }
        if let Some(share) = &self.o.share
            && let Err(e) = share.refresh_git_with(Some(self.closed.clone()))
        {
            (self.o.log)(&format!("its Git state not refreshed: {e}"))
        }
        let p = RemotePolicy::from(&(self.o.policy)());
        let wait = self.o.await_connect || self.when_lost() == WhenLost::NotRun;
        if self.report().state != LaneState::Ready {
            let route = self.commands(&p);
            if route.provisional || (wait && !route.globs.is_empty()) {
                self.ready(wait, Some(run));
            }
        }
        let (here, there) = self.split_route(files, &p);
        if there.is_empty() {
            return self.local(files, run, "");
        }
        if here.is_empty() {
            return self.remote(&there, run, wait);
        }
        let mut own = self.local(&here, run, "repository")?;
        if run.stop.load(Acquire) {
            return Ok(own);
        }
        if own.get("startupFailure").is_some() {
            defer(&mut own, &there);
            return Ok(own);
        }
        let remote = self.remote(&there, run, wait)?;
        Ok(merge_reports(&[
            ("here", own),
            (&format!("remote {}", self.target()), remote),
        ]))
    }
    fn remote(self: &Arc<Self>, files: &[Value], run: &RunRequest, wait: bool) -> Result<Value> {
        let Some(mut h) = self.ready(wait, Some(run)) else {
            return self.instead(files, run, None);
        };
        let id = run.id()?;
        let declared = files
            .iter()
            .map(|f| (self.o.hooks.declared_inputs)(f, id).unwrap_or_default())
            .collect::<Vec<_>>();
        for turn in 0..=1 {
            let result = self
                .inputs(&h, files, &declared)
                .and_then(|inputs| self.attempts(&h, files, run, inputs));
            match result {
                Ok(Some(tally)) => return self.settle(tally, run),
                Ok(None) => return Ok(cancelled()),
                Err(e @ Error::RemoteRefusal(_)) => {
                    self.down(Some(&h), e.clone(), None);
                    return self.instead(files, run, Some(e));
                }
                Err(e @ Error::Lost { timed_out, .. }) => {
                    self.down(Some(&h), e.clone(), None);
                    if turn == 0
                        && !timed_out
                        && self.when_lost() == WhenLost::NotRun
                        && !run.cancelled()
                        && !self.ending()
                    {
                        self.reach_now();
                        if let Some(new) = self.ready(true, Some(run)) {
                            h = new;
                            continue;
                        }
                    }
                    return self.instead(files, run, Some(e));
                }
                Err(e) => return Err(e),
            }
        }
        unreachable!()
    }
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
    fn settle(&self, mut tally: Tally, run: &RunRequest) -> Result<Value> {
        let name = format!("remote {}", self.target());
        let mut report = match tally.parts.len() {
            0 => None,
            1 => tally.parts.pop(),
            _ => Some(merge_reports(
                &tally
                    .parts
                    .into_iter()
                    .map(|v| (name.as_str(), v))
                    .collect::<Vec<_>>(),
            )),
        };
        if !tally.ignored.is_empty() {
            let paths = shown(&tally.ignored_paths);
            if RemotePolicy::from(&(self.o.policy)()).refuse_ignored {
                tally.reasons.push(format!(
                    "git-ignored input {paths} exists locally and is not synced to remote"
                ));
                tally.refused.extend(tally.ignored);
            } else if !run.cancelled() {
                let here = self.local(&tally.ignored, run, "ignored")?;
                self.status(&format!(
                    "ran {} files here whose git-ignored inputs are not synced to remote: {paths}",
                    tally.ignored.len()
                ));
                report = Some(match report {
                    None => here,
                    Some(part) => merge_reports(&[(&name, part), ("here", here)]),
                });
            }
        }
        if !tally.deferred.is_empty() {
            let r = report.get_or_insert_with(empty);
            let mut withheld = list(&r["withheld"]).to_vec();
            withheld.extend(tally.deferred);
            set(r, "withheld", withheld)
        }
        let reason = tally.reasons.join("; ");
        if !tally.refused.is_empty() {
            self.status(&format!("refused {} files: {reason}; list the test files that read them in remote.alwaysLocal",tally.refused.len()))
        }
        let Some(mut report) = report else {
            if run.cancelled() {
                return Ok(cancelled());
            }
            return self.instead(
                &tally.refused,
                run,
                Some(Error::RemoteRefusal(reason.into())),
            );
        };
        let mut again = self.guard(&report);
        for r in tally.coverage {
            if !again.iter().any(|f| {
                f["project"].as_js_str() == Some(&r.test_file.project)
                    && f["path"].as_js_str() == Some(&r.test_file.path)
            }) {
                match crate::coverage::shared_of(&r) {
                    Ok(record) => (self.o.hooks.coverage)(run.id()?, &r.test_file, record),
                    Err(e) => (self.o.log)(&format!("coverage: {}: {e}", r.test_file.path)),
                }
            }
        }
        if !again.is_empty() {
            report = without_files(&report, &again)
        }
        if report.get("startupFailure").is_some() {
            again.extend(tally.refused);
            defer(&mut report, &again);
            return Ok(report);
        }
        let local = self.when_lost() == WhenLost::Local;
        if local {
            again.extend_from_slice(&tally.refused)
        }
        if !again.is_empty() {
            report = merge_reports(&[(&name, report), ("here", self.local(&again, run, "here")?)])
        }
        if !local && !tally.refused.is_empty() {
            self.left(tally.refused.len());
            let why = refused(self.target(), &reason);
            add_reason(&mut report, &why);
        }
        Ok(report)
    }
}
use super::outcome::*;
