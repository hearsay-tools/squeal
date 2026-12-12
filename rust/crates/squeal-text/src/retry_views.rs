//! The values the retry texts read (`RecordedFacts`, `RetryFact`, `RetryWait`, `HostLoad`).

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, number, one_of, only_true, text, texts};
use crate::views::{LaneWait, Moment, SlotWait};

/// `RetryReason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryReason {
    Load,
    Environment,
}

impl RetryReason {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        one_of(
            value,
            what,
            &[("load", Self::Load), ("environment", Self::Environment)],
        )
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Load => "load",
            Self::Environment => "environment",
        }
    }
}

/// `RetryFact["outcome"]`: `pending`, or how an ended request ended (`RetryOutcome`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryOutcome {
    Pending,
    Passed,
    Failed,
    Unknown,
    Cancelled,
}

impl RetryOutcome {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        use RetryOutcome::*;
        let names = [
            ("pending", Pending),
            ("passed", Passed),
            ("failed", Failed),
            ("unknown", Unknown),
            ("cancelled", Cancelled),
        ];
        one_of(value, what, &names)
    }
}

/// `RetryFact`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryFact {
    pub reason: RetryReason,
    pub outcome: RetryOutcome,
}

impl RetryFact {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(RetryFact {
            reason: f.req("reason", RetryReason::decode)?,
            outcome: f.req("outcome", RetryOutcome::decode)?,
        })
    }
}

/// `RecordedFacts`: where and when a known failure was recorded.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedFacts {
    pub worktree_id: JsString,
    pub worktree_root: Option<JsString>,
    pub revision: f64,
    pub recorded_at: Option<f64>,
    pub load_per_cpu: Option<f64>,
    pub remote: Option<JsString>,
    pub retry: Option<RetryFact>,
    pub no_earlier_pass: Option<bool>,
}

impl RecordedFacts {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(RecordedFacts {
            worktree_id: f.req("worktreeId", text)?,
            worktree_root: f.nullable("worktreeRoot", text)?,
            revision: f.req("revision", number)?,
            recorded_at: f.opt("recordedAt", number)?,
            load_per_cpu: f.nullable("loadPerCpu", number)?,
            remote: f.opt("remote", text)?,
            retry: f.opt("retry", RetryFact::decode)?,
            no_earlier_pass: f.opt("noEarlierPass", only_true)?,
        })
    }
}

/// `HostLoad`: the one-minute load average, `None` where the platform has none, and the CPUs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HostLoad {
    pub one_minute: Option<f64>,
    pub cpus: f64,
}

impl HostLoad {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(HostLoad {
            one_minute: f.nullable("oneMinute", number)?,
            cpus: f.req("cpus", number)?,
        })
    }
}

/// `GateWait`: since when a `load` request has met the gate closed, and the time now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GateWait {
    pub since: Option<f64>,
    pub latest: Option<f64>,
    pub now: f64,
}

impl GateWait {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(GateWait {
            since: f.nullable("since", number)?,
            latest: f.opt("latest", number)?,
            now: f.req("now", number)?,
        })
    }
}

/// A configured group's lane, as a held retry's wait names it.
#[derive(Debug, Clone, PartialEq)]
pub enum GroupLane {
    Running {
        since: f64,
    },
    Waiting {
        wait: LaneWait,
        slot: Option<SlotWait>,
    },
}

/// `Exclude<RetryWait, { kind: "running" }>`: what holds a queued run that has not started.
#[derive(Debug, Clone, PartialEq)]
pub enum HoldWait {
    Tier {
        since: f64,
    },
    Slow {
        since: f64,
    },
    Fast {
        since: Option<f64>,
    },
    Pool,
    Load,
    Idle,
    Unknown,
    Slot {
        slot: Option<SlotWait>,
    },
    Group {
        group: JsString,
        at: Moment,
        after: Vec<JsString>,
        lane: Option<GroupLane>,
    },
}

impl HoldWait {
    /// A `RetryWait` other than `running`, which is the wrong type here.
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let kinds = [
            "tier", "slow", "fast", "pool", "load", "idle", "unknown", "slot", "group",
        ];
        let named: Vec<(&str, usize)> = kinds.iter().copied().zip(0..).collect();
        Ok(match f.req("kind", |v, w| one_of(v, w, &named))? {
            0 => HoldWait::Tier {
                since: f.req("since", number)?,
            },
            1 => HoldWait::Slow {
                since: f.req("since", number)?,
            },
            2 => HoldWait::Fast {
                since: f.nullable("since", number)?,
            },
            3 => HoldWait::Pool,
            4 => HoldWait::Load,
            5 => HoldWait::Idle,
            6 => HoldWait::Unknown,
            7 => HoldWait::Slot {
                slot: f.opt("slot", SlotWait::decode)?,
            },
            _ => HoldWait::Group {
                group: f.req("group", text)?,
                at: f.req("at", Moment::decode)?,
                after: f.req("after", texts)?,
                lane: f.nullable("lane", decode_lane)?,
            },
        })
    }
}

fn decode_lane(value: &Value, what: &str) -> Decoded<GroupLane> {
    let f = Fields::of(value, what)?;
    Ok(
        if f.req("kind", |v, w| {
            one_of(v, w, &[("running", true), ("waiting", false)])
        })? {
            GroupLane::Running {
                since: f.req("since", number)?,
            }
        } else {
            GroupLane::Waiting {
                wait: f.req("for", LaneWait::decode)?,
                slot: f.opt("slot", SlotWait::decode)?,
            }
        },
    )
}
