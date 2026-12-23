//! `fullSuiteText` (`src/core/state/header.ts`, spec 001 D7): the full-suite checkpoint, worded
//! as a request that did or did not complete.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, boolean, number, one_of};
use crate::detail::checks::failed_runners;
use crate::js;
use crate::js::num;

/// `CheckpointLane`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckpointLane {
    Fast,
    Slow,
}

impl CheckpointLane {
    fn name(self) -> &'static str {
        match self {
            CheckpointLane::Fast => "fast",
            CheckpointLane::Slow => "slow",
        }
    }
}

/// `FullSuiteState`, with the header's `revision` beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct FullSuiteHeader {
    pub revision: f64,
    pub at_current_revision: bool,
    pub last_completed_revision: Option<f64>,
    /// `lane`: a one-lane checkpoint after the last full one, its lane and revision.
    pub lane: Option<(CheckpointLane, f64)>,
    /// A runner has no listing because it failed (003-52).
    pub failed_runner: bool,
}

impl FullSuiteHeader {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let suite = f.req("fullSuite", |v, w| {
            let s = Fields::of(v, w)?;
            let lane = |v: &Value, w: &str| {
                let l = Fields::of(v, w)?;
                let name = l.req("lane", |v, w| {
                    one_of(
                        v,
                        w,
                        &[
                            ("fast", CheckpointLane::Fast),
                            ("slow", CheckpointLane::Slow),
                        ],
                    )
                })?;
                Ok((name, l.req("revision", number)?))
            };
            Ok((
                s.req("atCurrentRevision", boolean)?,
                s.nullable("lastCompletedRevision", number)?,
                s.opt("lane", lane)?,
            ))
        })?;
        Ok(FullSuiteHeader {
            revision: f.req("revision", number)?,
            at_current_revision: suite.0,
            last_completed_revision: suite.1,
            lane: suite.2,
            failed_runner: failed_runners(&f)?.is_some(),
        })
    }
}

/// `fullSuiteText(header, command)`.
pub fn full_suite_text(h: &FullSuiteHeader, command: &JsString) -> JsString {
    let revision = num(h.revision);
    if h.at_current_revision {
        return format!("completed at revision {revision}").into();
    }
    if h.failed_runner {
        return format!(
            "none is complete at revision {revision}: it cannot cover the test files of a failed runner"
        )
        .into();
    }
    let none = match h.last_completed_revision {
        None => "none completed at any revision".to_owned(),
        Some(r) => format!("none completed since revision {}", num(r)),
    };
    let lane = match h.lane {
        None => String::new(),
        Some((lane, at)) => format!(
            "; only the {} lane completed, at revision {}",
            lane.name(),
            num(at)
        ),
    };
    js![
        none,
        lane,
        " (the counts are for revision ",
        revision,
        "; `",
        command,
        " run --all` requests one)"
    ]
}
