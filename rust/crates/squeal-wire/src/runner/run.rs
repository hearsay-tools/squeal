use super::{Pending, Session};
use crate::{Cancel, Client, ClientError, Method, Notice, WireError, WireError::Invalid};
use squeal_json::{JsString, Value};
use squeal_store::repos::TestFileRef;
use std::time::Duration;

/// The kit cuts. A stop also interrupts process runners; a step-down
/// lets Vitest retain files that finish whole during its grace period.
/// A scheduler's backlog or supersession cut signals the run only, with the
/// reason the Vitest host already names (032-354; TS `yields.ts` abort).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum CancelCause {
    Stop,
    StepDown,
    Backlog,
    Supersession,
    Yield,
}

/// The host can finish between requests. A negative acknowledgement leaves
/// the terminal report authoritative, not evidence that we cut the run.
#[must_use]
pub struct CancelDelivery {
    stop: Option<Pending<bool>>,
    signal: Pending<bool>,
    found: bool,
}
impl CancelDelivery {
    /// Poll without blocking beforeForce. True only when every requested
    /// controller found the run. The caller still needs its terminal report.
    pub fn try_take(&mut self) -> Option<Result<bool, ClientError>> {
        if let Some(stop) = &mut self.stop {
            match stop.try_take()? {
                Ok(found) => self.found = found,
                Err(e) => return Some(Err(e)),
            }
            self.stop = None;
        }
        Some(self.signal.try_take()?.map(|signal| self.found && signal))
    }
}

fn found(v: Value) -> Result<bool, WireError> {
    v.as_bool().ok_or(Invalid("cancel"))
}

impl Client {
    /// Submit both requests up front. Waiting on stop first can strand the
    /// signal-only adapter. Each uses the existing protocol 1 cancel method.
    pub fn cancel_with(
        &mut self,
        run: i64,
        cause: CancelCause,
        timeout: Duration,
    ) -> Result<CancelDelivery, ClientError> {
        let (stop, reason) = match cause {
            CancelCause::Stop => (
                Some(Pending::new(
                    self.cancel(run, Cancel::Stop, None, timeout)?,
                    found,
                )),
                "stop",
            ),
            CancelCause::StepDown => (None, "step-down"),
            CancelCause::Backlog => (None, "backlog"),
            CancelCause::Supersession => (None, "supersession"),
            CancelCause::Yield => (None, "yield"),
        };
        let signal = self.cancel(run, Cancel::Signal, Some(reason.into()), timeout)?;
        Ok(CancelDelivery {
            stop,
            signal: Pending::new(signal, found),
            found: true,
        })
    }

    /// Routed local runs already have wire file references. Keep their reply
    /// pollable on the same thread that drains events and cancellation.
    pub fn run_pending(
        &mut self,
        files: Value,
        options: Value,
        timeout: Duration,
    ) -> Result<Pending<Value>, ClientError> {
        let call = self.request(Method::Run, vec![files, options], timeout)?;
        Ok(Pending::new(call, report))
    }
}

impl Session {
    pub fn cancel_with(
        &mut self,
        run: i64,
        cause: CancelCause,
        timeout: Duration,
    ) -> Result<CancelDelivery, ClientError> {
        self.client.cancel_with(run, cause, timeout)
    }

    /// `options` is WireRunOptions. `timeout` is a separate, finite transport
    /// budget, including when timeoutMs is null. It starts at submission.
    pub fn run(
        &mut self,
        files: &[TestFileRef],
        options: Value,
        timeout: Duration,
    ) -> Result<Pending<Value>, ClientError> {
        if options["runId"].as_js_str().is_none()
            || !options["logDir"]
                .as_str()
                .is_some_and(|p| p.starts_with('/'))
            || !options
                .get("timeoutMs")
                .is_some_and(|v| v.is_null() || milliseconds(v))
        {
            return Err(Invalid("WireRunOptions").into());
        }
        let files = Value::Array(files.iter().map(TestFileRef::json).collect());
        self.client.run_pending(files, options, timeout)
    }

    /// After the beforeForce hook finishes, even if it failed.
    pub fn forced(&self, run: i64) -> Result<(), ClientError> {
        self.client.notice(Notice::Forced(run))
    }

    /// The boolean says whether the host found the run, not whether it ended.
    pub fn cancel(
        &mut self,
        run: i64,
        which: Cancel,
        reason: Option<JsString>,
        timeout: Duration,
    ) -> Result<Pending<bool>, ClientError> {
        let call = self.client.cancel(run, which, reason, timeout)?;
        Ok(Pending::new(call, found))
    }
}

fn milliseconds(v: &Value) -> bool {
    match v {
        Value::Real(n) => n.is_finite() && *n >= 0.0,
        Value::Int(n) => *n >= 0,
        _ => false,
    }
}

// Check the envelope, not acceptance. Pass through every ordered error,
// runtime observation and provenance field for the engine's stability check.
fn report(v: Value) -> Result<Value, WireError> {
    if !matches!(
        v["end"].as_str(),
        Some("completed" | "timed-out" | "crashed")
    ) || !milliseconds(&v["durationMs"])
        || v["completedFiles"].as_array().is_none()
        || v["results"].as_array().is_none()
        || v["fileErrors"].as_array().is_none()
        || !matches!(v.get("failure"), Some(Value::Null | Value::String(_)))
    {
        return Err(Invalid("RunReport"));
    }
    Ok(v)
}
