use super::*;
use crate::exec_host::{ExecBeginOutcome, ExecEndOutcome};
use squeal_json::JsString;
use std::collections::HashSet;

impl<R: PoolRemote> PoolRouter<R> {
    pub fn sleep_remote(&self) -> Result<SleepOutcome> {
        if let Some(remote) = self.remote() {
            return remote.share().sleep();
        }
        let reason = if !self.bound() {
            format!(
                "{} is bound to no pool yet",
                stack_label(&self.core.o.stack)
            )
        } else {
            let label = self
                .bound_pool()
                .map_or_else(|| "this machine".into(), |name| format!("pool {name}"));
            format!("{label} runs this worktree's tests here")
        };
        Ok(SleepOutcome::None(format!("no remote lane: {reason}")))
    }
    /// Join exactly one walk, never the retry timer.
    pub fn exec_begin(&self, token: impl Into<JsString>) -> Result<ExecBeginOutcome> {
        if !self.core.ended() {
            self.wake()
        }
        if self.core.ended() {
            return Ok(ExecBeginOutcome::Refused("the daemon is exiting".into()));
        }
        if let Some(remote) = self.remote()
            && let Some(lanes) = remote.exec_lanes()
        {
            return lanes.begin(token);
        }
        if self.bound() {
            let reason = self.bound_pool().map_or_else(
                || {
                    format!(
                        "{} runs this worktree's commands here",
                        stack_label(&self.core.o.stack)
                    )
                },
                |pool| format!("pool {pool} is this machine"),
            );
            return Ok(ExecBeginOutcome::Local(reason.into()));
        }
        Ok(ExecBeginOutcome::Refused(
            format!("no pool took the command: {}", self.summary()).into(),
        ))
    }
    pub fn exec_end(&self, token: impl Into<JsString>) -> ExecEndOutcome {
        let token = token.into();
        if let Some(remote) = self.remote()
            && let Some(lanes) = remote.exec_lanes()
        {
            return lanes.end(token);
        }
        let mut reason = JsString::from("no squeal exec ");
        reason.push_js(&token);
        reason.push_str(" is on a remote pool");
        ExecEndOutcome::None(reason)
    }
    pub fn exec_reconcile(&self, live: &HashSet<JsString>) {
        if let Some(remote) = self.remote()
            && let Some(lanes) = remote.exec_lanes()
        {
            lanes.reconcile(live)
        }
    }
}
