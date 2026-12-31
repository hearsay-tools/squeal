use super::outcome::*;
use super::*;
use crate::commands_there::CommandRoute;
use attempt::AttemptOutcome;

use squeal_policy::InputMatcher;
use std::cell::OnceCell;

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
    /// Reading the policy costs more than all the rest here. A caller that asks
    /// about many files at one moment passes the same cell for each (032-559).
    pub fn runs_remotely(
        &self,
        tier: RemoteTier,
        file: &Value,
        policy: &OnceCell<RemotePolicy>,
    ) -> bool {
        !self.ending()
            && self.o.config.lanes.contains(&tier)
            && (self.report().state == LaneState::Ready || self.when_lost() == WhenLost::NotRun)
            && !self
                .split_route(
                    std::slice::from_ref(file),
                    policy.get_or_init(|| RemotePolicy::from(&(self.o.policy)())),
                )
                .1
                .is_empty()
    }
    pub(super) fn abort_launch(&self, run: &RunRequest) -> bool {
        run.stopping() || self.ending() || run.abort_before_launch()
    }
    pub(super) fn local(&self, files: &[Value], run: &RunRequest, dir: &str) -> Result<Value> {
        if self.abort_launch(run) {
            return Ok(cancelled());
        }
        let mut request = run.clone();
        if let Some(permits) = request.permits.take() {
            if permits.queues() {
                return Ok(returned(files));
            }
            let Some(grant) = permits.back(run) else {
                run.abort_before_launch();
                return Ok(cancelled());
            };
            if let Some(width) = grant {
                set(&mut request.options, "workers", width as i64)
            }
        }
        if !dir.is_empty() {
            request.logs.push(dir);
            set(
                &mut request.options,
                "logDir",
                request.logs.to_str().ok_or("invalid log directory")?,
            );
        }
        if self.abort_launch(run) {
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
        if self.abort_launch(run) {
            return Ok(cancelled());
        }
        let here = run.permits.as_ref().is_some_and(|p| p.here());
        if files.is_empty()
            || here
            || !(self.o.config.lanes).contains(&remote_tier_of(&run.options))
        {
            return self.local(files, run, "");
        }
        // The machine owner can itself be inside the sleep callback. Only
        // ready() may wait for sleep, after routing and cancellation checks.
        if let Some(share) = &self.o.share
            && !self.state.lock().unwrap().sleeping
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
        if self.abort_launch(run) {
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
            if self.abort_launch(run) {
                return Ok(cancelled());
            }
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
                Ok(AttemptOutcome::Finished(tally)) => return self.settle(tally, run),
                Ok(AttemptOutcome::Cancelled) => return Ok(cancelled()),
                Ok(AttemptOutcome::Timeout(e, duration)) => {
                    self.down(Some(&h), e.clone(), None);
                    let mut out = self.instead(files, run, Some(e))?;
                    if out["notRun"]["kind"] == "remote-lost" {
                        set(&mut out, "durationMs", duration);
                    }
                    return Ok(out);
                }
                Err(e @ Error::RemoteRefusal(_)) => {
                    self.down(Some(&h), e.clone(), None);
                    return self.instead(files, run, Some(e));
                }
                Err(e @ Error::Lost { timed_out, .. }) => {
                    self.down(Some(&h), e.clone(), None);
                    if turn == 0
                        && !timed_out
                        && self.when_lost() == WhenLost::NotRun
                        && !run.interrupted()
                        && !self.ending()
                    {
                        (self.o.log)(&format!(
                            "remote {}: connection dropped ({e}); reconnecting once before giving up",
                            self.target()
                        ));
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
}
