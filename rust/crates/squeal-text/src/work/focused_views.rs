//! The focused runs and pending files the work lines read (`StatusFocused`,
//! `PendingTestFiles`, `src/core/types/status.ts` and `standing.ts`), as typed views.

use squeal_json::{JsString, Value};

use crate::check::CheckId;
use crate::decode::{Decoded, Fields, boolean, list, number, one_of, text, texts};
use crate::views::TestFileRef;

/// `SourceLocation`.
#[derive(Debug, Clone, PartialEq)]
pub struct SourceLocation {
    pub path: JsString,
    pub line: f64,
    pub column: f64,
}

impl SourceLocation {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(SourceLocation {
            path: f.req("path", text)?,
            line: f.req("line", number)?,
            column: f.req("column", number)?,
        })
    }
}

/// `TestFileFrame`: the first frame of a failure in its check's own test file.
#[derive(Debug, Clone, PartialEq)]
pub struct TestFileFrame {
    pub path: JsString,
    pub line: f64,
    pub column: Option<f64>,
}

impl TestFileFrame {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(TestFileFrame {
            path: f.req("path", text)?,
            line: f.req("line", number)?,
            column: f.opt("column", number)?,
        })
    }
}

/// `RunOutcome`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunOutcome {
    Pass,
    Fail,
    Skip,
}

impl RunOutcome {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let names = [
            ("pass", RunOutcome::Pass),
            ("fail", RunOutcome::Fail),
            ("skip", RunOutcome::Skip),
        ];
        one_of(value, what, &names)
    }

    pub fn name(self) -> &'static str {
        match self {
            RunOutcome::Pass => "pass",
            RunOutcome::Fail => "fail",
            RunOutcome::Skip => "skip",
        }
    }
}

/// `StatusFocusedCheck`, the fields its lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct FocusedCheck {
    pub check: CheckId,
    pub name: JsString,
    pub outcome: RunOutcome,
    pub summary: Option<JsString>,
    pub location: Option<SourceLocation>,
}

impl FocusedCheck {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(FocusedCheck {
            check: f.req("check", CheckId::decode)?,
            name: f.req("name", text)?,
            outcome: f.req("outcome", RunOutcome::decode)?,
            summary: f.nullable("summary", text)?,
            location: f.nullable("location", SourceLocation::decode)?,
        })
    }
}

/// `StatusFocused["end"]`: how a focused run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FocusedEnd {
    Completed,
    Discarded,
    Crashed,
    TimedOut,
    Cancelled,
}

impl FocusedEnd {
    pub fn name(self) -> &'static str {
        match self {
            FocusedEnd::Completed => "completed",
            FocusedEnd::Discarded => "discarded",
            FocusedEnd::Crashed => "crashed",
            FocusedEnd::TimedOut => "timed-out",
            FocusedEnd::Cancelled => "cancelled",
        }
    }
}

/// `PendingPhase`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Queued,
    Running,
}

/// `StatusFocused`, the fields its lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct Focused {
    pub test_file: TestFileRef,
    pub revision: f64,
    pub texts: Vec<JsString>,
    pub started_at: f64,
    pub ended_at: Option<f64>,
    pub end: Option<FocusedEnd>,
    pub reason: Option<JsString>,
    pub collected: Option<f64>,
    pub matched: Option<f64>,
    pub checks: Vec<FocusedCheck>,
    pub more: f64,
    /// `outcomes`: pass, fail, skip.
    pub outcomes: Option<[f64; 3]>,
    pub applies: bool,
    /// `phase`: absent from a payload before the field (`None`), else the phase or `null`.
    pub phase: Option<Option<Phase>>,
}

impl Focused {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let ends = [
            ("completed", FocusedEnd::Completed),
            ("discarded", FocusedEnd::Discarded),
            ("crashed", FocusedEnd::Crashed),
            ("timed-out", FocusedEnd::TimedOut),
            ("cancelled", FocusedEnd::Cancelled),
        ];
        let phases = [("queued", Phase::Queued), ("running", Phase::Running)];
        let outcomes = |v: &Value, w: &str| {
            let o = Fields::of(v, w)?;
            Ok([
                o.req("pass", number)?,
                o.req("fail", number)?,
                o.req("skip", number)?,
            ])
        };
        Ok(Focused {
            test_file: f.req("testFile", TestFileRef::decode)?,
            revision: f.req("revision", number)?,
            texts: f.req("texts", texts)?,
            started_at: f.req("startedAt", number)?,
            ended_at: f.nullable("endedAt", number)?,
            end: f.nullable("end", |v, w| one_of(v, w, &ends))?,
            reason: f.nullable("reason", text)?,
            collected: f.nullable("collected", number)?,
            matched: f.nullable("matched", number)?,
            checks: f.req("checks", |v, w| list(v, w, FocusedCheck::decode))?,
            more: f.req("more", number)?,
            outcomes: f.opt("outcomes", outcomes)?,
            applies: f.req("applies", boolean)?,
            phase: f.opt("phase", |v, w| {
                if v.is_null() {
                    Ok(None)
                } else {
                    one_of(v, w, &phases).map(Some)
                }
            })?,
        })
    }
}

/// `PhaseFiles`.
#[derive(Debug, Clone, PartialEq)]
pub struct PhaseFiles {
    pub files: Vec<TestFileRef>,
    pub omitted: f64,
}

impl PhaseFiles {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(PhaseFiles {
            files: f.req("files", |v, w| list(v, w, TestFileRef::decode))?,
            omitted: f.req("omitted", number)?,
        })
    }
}

/// `PendingTestFiles`, the running and queued phases the lines name.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingTestFiles {
    pub running: PhaseFiles,
    pub queued: PhaseFiles,
}

impl PendingTestFiles {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        // `onRequest` is part of the type; no line reads it, but a wrong type still fails.
        f.opt("onRequest", PhaseFiles::decode)?;
        Ok(PendingTestFiles {
            running: f.req("running", PhaseFiles::decode)?,
            queued: f.req("queued", PhaseFiles::decode)?,
        })
    }
}
