//! Only the fields `describeFailure` reads. Keep the original ordered values,
//! including stack and runner-specific fields, for `failure_text`.

use squeal_json::{JsString, Value};

/// A source location.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceLocation {
    pub path: JsString,
    pub line: i64,
    pub column: i64,
}

/// Where a file-level error happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Load,
    AfterTests,
    Setup,
}

/// One link of an error's cause chain.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cause {
    pub message: JsString,
    pub code: Option<JsString>,
}

/// The fields of a `CheckError` the fingerprint and summary read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckError {
    pub name: JsString,
    pub message: JsString,
    pub location: Option<SourceLocation>,
    pub diff: Option<JsString>,
    pub code: Option<JsString>,
    pub causes: Vec<Cause>,
    pub phase: Option<Phase>,
    pub recorder: Option<JsString>,
}

impl SourceLocation {
    pub fn from_json(value: &Value) -> Option<Self> {
        Some(Self {
            path: value["path"].as_js_str()?.clone(),
            line: coordinate(&value["line"])?,
            column: coordinate(&value["column"])?,
        })
    }
}

fn coordinate(value: &Value) -> Option<i64> {
    match value {
        Value::Real(x) if x.fract() == 0.0 => Some(*x as i64),
        _ => value.as_i64(),
    }
}

impl From<&Value> for CheckError {
    fn from(value: &Value) -> Self {
        let causes = value["causes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| Cause {
                message: c["message"].as_js_str().cloned().unwrap_or_default(),
                code: c["code"].as_js_str().cloned(),
            })
            .collect();
        Self {
            name: value["name"].as_js_str().cloned().unwrap_or_default(),
            message: value["message"].as_js_str().cloned().unwrap_or_default(),
            location: SourceLocation::from_json(&value["location"]),
            diff: value["diff"].as_js_str().cloned(),
            code: value["code"].as_js_str().cloned(),
            causes,
            phase: match value["phase"].as_str() {
                Some("load") => Some(Phase::Load),
                Some("after-tests") => Some(Phase::AfterTests),
                Some("setup") => Some(Phase::Setup),
                _ => None,
            },
            recorder: value["recorder"].as_js_str().cloned(),
        }
    }
}
