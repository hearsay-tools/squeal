//! `Standing` and the values it holds (`src/core/types/standing.ts`), as typed views: what a
//! test file without a verdict waits for. Each view holds the fields `nextStep` and the work
//! lines read; a field of the wrong type fails the decode.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, boolean, list, number, one_of, only_true, text};
use crate::retry_views::HostLoad;
use crate::views::{Moment, TestFileRef};
use crate::work::views::{HeldSlot, Hold};

/// A field TypeScript types as the literal `true`: absent reads `false`, `false` fails.
pub(crate) fn flag(f: &Fields<'_>, key: &str) -> Decoded<bool> {
    Ok(f.opt(key, only_true)?.is_some())
}

/// The `kind` of a tagged union, by index into `names`.
pub(crate) fn kind_of(f: &Fields<'_>, names: &[&str]) -> Decoded<usize> {
    let named: Vec<(&str, usize)> = names.iter().copied().zip(0..).collect();
    f.req("kind", |v, w| one_of(v, w, &named))
}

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

/// `Standing` `running`.
#[derive(Debug, Clone, PartialEq)]
pub struct Running {
    pub lane: JsString,
    pub since: Option<f64>,
    pub files: Option<f64>,
    /// `setup.file`.
    pub setup: Option<JsString>,
    pub yields: Option<TierYield>,
    pub ended: Option<f64>,
    pub last_yield: Option<LastYield>,
    pub batch: Option<BatchPlace>,
    pub yields_since: Option<f64>,
    pub overrun: Option<FileOverrun>,
    pub pool: Option<PoolWait>,
}

/// `Standing` `queued`.
#[derive(Debug, Clone, PartialEq)]
pub struct Queued {
    pub lane: JsString,
    pub behind: Option<f64>,
    pub files: Option<f64>,
    pub promoted: Option<bool>,
    pub yields: Option<TierYield>,
    pub quiet_until: Option<f64>,
    pub quiet_catch_up: bool,
    pub pool: Option<PoolWait>,
    pub last_yield: Option<LastYield>,
    pub batch: Option<BatchPlace>,
}

/// A stale file's last verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
    Skip,
}

/// What `outageOf` makes of a `NotRunReason`: the outage's state, or none.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outage {
    None,
    Unreachable,
    Refused,
    NotConnected,
}

/// A `NotRunReason`, read as `outageOf` reads it (`src/core/not-run.ts`): its kind, a lost
/// remote's `whenLost`, a planning outage's `state`, and each of several.
pub fn outage_of(value: &Value, what: &str) -> Decoded<Outage> {
    let f = Fields::of(value, what)?;
    let names = [
        "remote-unreachable",
        "remote-lost",
        "remote-refused",
        "not-planned",
        "pool-full",
        "unbound",
        "lane-closed",
        "container",
        "cancelled",
        "several",
    ];
    Ok(match kind_of(&f, &names)? {
        0 => Outage::Unreachable,
        1 => {
            let when = [("not-run", true), ("local", false)];
            if f.req("whenLost", |v, w| one_of(v, w, &when))? {
                Outage::Unreachable
            } else {
                Outage::None
            }
        }
        2 => Outage::Refused,
        3 => {
            let states = [
                ("not connected", Outage::NotConnected),
                ("refused", Outage::Refused),
                ("unreachable", Outage::Unreachable),
            ];
            f.req("state", |v, w| one_of(v, w, &states))?
        }
        9 => {
            // `reasons.map(outageOf).find(o => o !== null)`: every one is read, the first
            // outage kept.
            let all = f.req("reasons", |v, w| list(v, w, outage_of))?;
            all.into_iter()
                .find(|o| *o != Outage::None)
                .unwrap_or(Outage::None)
        }
        _ => Outage::None,
    })
}

/// `Standing`: one state of `nextStep`'s table.
#[derive(Debug, Clone, PartialEq)]
pub enum Standing {
    NoDaemon {
        since: Option<f64>,
        revision: f64,
    },
    Unlisted {
        revision: f64,
        call_bound_ms: f64,
        yields: Option<TierYield>,
        run: Option<WaitedRun>,
        runners: Option<Vec<JsString>>,
    },
    Stale {
        verdict: Option<Verdict>,
        lookup_only: bool,
        not_current: Option<f64>,
    },
    NeverRun {
        lookup_only: bool,
        not_current: Option<f64>,
    },
    TimedOut {
        reason: JsString,
        load: Option<HostLoad>,
        not_current: Option<f64>,
    },
    NoResult {
        reason: JsString,
        not_current: Option<f64>,
    },
    SetupFailed,
    Runner {
        reason: JsString,
        outage: Option<Outage>,
    },
    NoInstall {
        command: Option<JsString>,
    },
    Running(Box<Running>),
    Queued(Box<Queued>),
    Claim {
        worktree: JsString,
        until: Option<f64>,
    },
    Asked,
    OnHold {
        hold: Hold,
    },
    RemoteUnbound {
        reason: JsString,
    },
    Slow {
        pauses_only: bool,
        slot: Option<HeldSlot>,
        group: Option<(JsString, Moment)>,
    },
    Checkpoint,
}

/// Every `Standing` kind, in `nextStep`'s order.
pub const STANDING_KINDS: [&str; 17] = [
    "no-daemon",
    "unlisted",
    "stale",
    "never-run",
    "timed-out",
    "no-result",
    "setup-failed",
    "runner",
    "no-install",
    "running",
    "queued",
    "claim",
    "asked",
    "on-hold",
    "remote-unbound",
    "slow",
    "checkpoint",
];

impl Standing {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Standing::decode_kind(&f, kind_of(&f, &STANDING_KINDS)?)
    }

    /// The standing of kind `STANDING_KINDS[kind]` from its fields.
    pub(crate) fn decode_kind(f: &Fields<'_>, kind: usize) -> Decoded<Self> {
        let not_current = || f.opt("notCurrent", number);
        let lookup_only = || f.req("lookupOnly", boolean);
        Ok(match kind {
            0 => Standing::NoDaemon {
                since: f.nullable("since", number)?,
                revision: f.req("revision", number)?,
            },
            1 => Standing::Unlisted {
                revision: f.req("revision", number)?,
                call_bound_ms: f.req("callBoundMs", number)?,
                yields: f.opt("yields", TierYield::decode)?,
                run: f.opt("run", WaitedRun::decode)?,
                runners: f.opt("runners", crate::decode::texts)?,
            },
            2 => {
                let verdicts = [
                    ("pass", Verdict::Pass),
                    ("fail", Verdict::Fail),
                    ("skip", Verdict::Skip),
                ];
                Standing::Stale {
                    verdict: f.nullable("verdict", |v, w| one_of(v, w, &verdicts))?,
                    lookup_only: lookup_only()?,
                    not_current: not_current()?,
                }
            }
            3 => Standing::NeverRun {
                lookup_only: lookup_only()?,
                not_current: not_current()?,
            },
            4 => Standing::TimedOut {
                reason: f.req("reason", text)?,
                load: f.nullable("load", HostLoad::decode)?,
                not_current: not_current()?,
            },
            5 => Standing::NoResult {
                reason: f.req("reason", text)?,
                not_current: not_current()?,
            },
            6 => Standing::SetupFailed,
            7 => Standing::Runner {
                reason: f.req("reason", text)?,
                outage: f.opt("notRun", outage_of)?,
            },
            8 => Standing::NoInstall {
                command: f.nullable("command", text)?,
            },
            9 => Standing::Running(Box::new(Running {
                lane: f.req("lane", text)?,
                since: f.nullable("since", number)?,
                files: f.opt("files", number)?,
                setup: f.opt("setup", |v, w| Fields::of(v, w)?.req("file", text))?,
                yields: f.opt("yields", TierYield::decode)?,
                ended: f.opt("ended", number)?,
                last_yield: f.opt("lastYield", LastYield::decode)?,
                batch: f.opt("batch", BatchPlace::decode)?,
                yields_since: f.opt("yieldsSince", number)?,
                overrun: f.opt("overrun", FileOverrun::decode)?,
                pool: f.opt("pool", PoolWait::decode)?,
            })),
            10 => Standing::Queued(Box::new(Queued {
                lane: f.req("lane", text)?,
                behind: f.nullable("behind", number)?,
                files: f.opt("files", number)?,
                promoted: f.opt("promoted", boolean)?,
                yields: f.opt("yields", TierYield::decode)?,
                quiet_until: f.opt("quietUntil", number)?,
                quiet_catch_up: flag(f, "quietCatchUp")?,
                pool: f.opt("pool", PoolWait::decode)?,
                last_yield: f.opt("lastYield", LastYield::decode)?,
                batch: f.opt("batch", BatchPlace::decode)?,
            })),
            11 => Standing::Claim {
                worktree: f.req("worktree", text)?,
                until: f.nullable("until", number)?,
            },
            12 => Standing::Asked,
            13 => Standing::OnHold {
                hold: f.req("hold", Hold::decode)?,
            },
            14 => Standing::RemoteUnbound {
                reason: f.req("reason", text)?,
            },
            15 => Standing::Slow {
                pauses_only: flag(f, "pausesOnly")?,
                slot: f.opt("slot", HeldSlot::decode)?,
                group: f.opt("group", |v, w| {
                    let g = Fields::of(v, w)?;
                    Ok((g.req("name", text)?, g.req("at", Moment::decode)?))
                })?,
            },
            _ => Standing::Checkpoint,
        })
    }
}
