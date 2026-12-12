//! The values a running or queued `Standing` holds (`src/core/types/standing.ts`): a tier's
//! yield, its lane's last yield, the run a listing waits for, an overrun, a batch and a pool
//! wait, as typed views.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, list, number, one_of, text};
use crate::views::TestFileRef;
use crate::work::standing::kind_of;

/// `TierYield`: whether a running tier yields, or why not.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TierYield {
    Yields,
    Remainder { remainder_ms: f64 },
    Overrun { yields_at: f64 },
    Cut,
    Turn,
    Runner,
    Named,
}

impl TierYield {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let names = [
            "yields",
            "remainder",
            "overrun",
            "cut",
            "turn",
            "runner",
            "named",
        ];
        Ok(match kind_of(&f, &names)? {
            0 => TierYield::Yields,
            1 => TierYield::Remainder {
                remainder_ms: f.req("remainderMs", number)?,
            },
            2 => TierYield::Overrun {
                yields_at: f.req("yieldsAt", number)?,
            },
            3 => TierYield::Cut,
            4 => TierYield::Turn,
            5 => TierYield::Runner,
            _ => TierYield::Named,
        })
    }
}

/// `LastYield["to"]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum YieldTo {
    Edit,
    Promoted,
    Runner,
}

/// `LastYield`: the last yield in a lane.
#[derive(Debug, Clone, PartialEq)]
pub struct LastYield {
    pub at: f64,
    pub to: YieldTo,
    /// `rule === "remainder"`; else `"overrun"`.
    pub by_remainder: bool,
    pub remainder_ms: f64,
    pub files: Vec<TestFileRef>,
    pub run_started_at: f64,
    pub run_ended_at: Option<f64>,
}

impl LastYield {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let to = [
            ("edit", YieldTo::Edit),
            ("promoted", YieldTo::Promoted),
            ("runner", YieldTo::Runner),
        ];
        let rule = [("remainder", true), ("overrun", false)];
        Ok(LastYield {
            at: f.req("at", number)?,
            to: f.req("to", |v, w| one_of(v, w, &to))?,
            by_remainder: f.req("rule", |v, w| one_of(v, w, &rule))?,
            remainder_ms: f.req("remainderMs", number)?,
            files: f.req("files", |v, w| list(v, w, TestFileRef::decode))?,
            run_started_at: f.req("runStartedAt", number)?,
            run_ended_at: f.nullable("runEndedAt", number)?,
        })
    }
}

/// `WaitedRun`: the run an unlisted revision's listing waits for.
#[derive(Debug, Clone, PartialEq)]
pub struct WaitedRun {
    pub lane: JsString,
    pub since: f64,
    pub files: f64,
    pub ended: Option<f64>,
}

impl WaitedRun {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(WaitedRun {
            lane: f.req("lane", text)?,
            since: f.req("since", number)?,
            files: f.req("files", number)?,
            ended: f.opt("ended", number)?,
        })
    }
}

/// `LaneWaits`: what an overrunning file's lane waits for, beyond running beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneWaits {
    Either,
    It,
}

/// `FileOverrun`: a running file past its usual time.
#[derive(Debug, Clone, PartialEq)]
pub struct FileOverrun {
    pub path: JsString,
    pub ran_ms: f64,
    pub usual_ms: Option<f64>,
    pub deadline: Option<f64>,
    pub lane_waits: Option<LaneWaits>,
}

impl FileOverrun {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let waits = [("either", LaneWaits::Either), ("it", LaneWaits::It)];
        Ok(FileOverrun {
            path: f.req("path", text)?,
            ran_ms: f.req("ranMs", number)?,
            usual_ms: f.nullable("usualMs", number)?,
            deadline: f.nullable("deadline", number)?,
            lane_waits: f.opt("laneWaits", |v, w| one_of(v, w, &waits))?,
        })
    }
}

/// `BatchPlace`: a file's batch among its tier's.
#[derive(Debug, Clone, PartialEq)]
pub struct BatchPlace {
    pub position: f64,
    pub of: f64,
    pub files: f64,
    pub estimated_end: Option<f64>,
}

impl BatchPlace {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(BatchPlace {
            position: f.req("position", number)?,
            of: f.req("of", number)?,
            files: f.req("files", number)?,
            estimated_end: f.nullable("estimatedEnd", number)?,
        })
    }
}

/// `PoolWait`: a lane's tier the CPU pool refused, since when, and the pool's gate.
#[derive(Debug, Clone, PartialEq)]
pub struct PoolWait {
    pub busy_cores: Option<f64>,
    pub cpus: f64,
    pub host_slots: f64,
    pub grants: f64,
    pub since: f64,
}

impl PoolWait {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(PoolWait {
            busy_cores: f.nullable("busyCores", number)?,
            cpus: f.req("cpus", number)?,
            host_slots: f.req("hostSlots", number)?,
            grants: f.req("grants", number)?,
            since: f.req("since", number)?,
        })
    }
}
