use super::{Pending, Session};
use crate::{Cancel, ClientError, Method, Notice, WireError, WireError::Invalid};
use squeal_json::{JsString, Value};
use squeal_store::repos::TestFileRef;
use std::time::Duration;

impl Session {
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
        let call = self
            .client
            .request(Method::Run, vec![files, options], timeout)?;
        Ok(Pending::new(call, report))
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
        Ok(Pending::new(call, |v| v.as_bool().ok_or(Invalid("cancel"))))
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
