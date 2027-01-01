//! `Standing` and the values it holds (`src/core/types/standing.ts`), as typed views: what a
//! test file without a verdict waits for. Each view holds the fields `nextStep` and the work
//! lines read; a field of the wrong type fails the decode.

use squeal_json::{JsString, Value};

use crate::decode::{Decoded, Fields, boolean, list, number, one_of, only_true, text};
use crate::retry_views::HostLoad;
use crate::views::Moment;
use crate::work::views::{HeldSlot, Hold};

pub use crate::work::tier_views::{
    BatchPlace, FileOverrun, LaneWaits, LastYield, PoolWait, TierYield, WaitedRun, YieldTo,
};

/// A field TypeScript types as the literal `true`: absent reads `false`, `false` fails.
pub(crate) fn flag(f: &Fields<'_>, key: &str) -> Decoded<bool> {
    Ok(f.opt(key, only_true)?.is_some())
}

/// The `kind` of a tagged union, by index into `names`.
pub(crate) fn kind_of(f: &Fields<'_>, names: &[&str]) -> Decoded<usize> {
    let named: Vec<(&str, usize)> = names.iter().copied().zip(0..).collect();
    f.req("kind", |v, w| one_of(v, w, &named))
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
    pub running_now: Option<RunningNow>,
}

/// What a native daemon runs in the lane of a queued file: one test file, and how many others.
#[derive(Debug, Clone, PartialEq)]
pub struct RunningNow {
    pub path: JsString,
    pub others: f64,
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
        /// A running daemon did not tell its queue (032-575).
        queue_unknown: bool,
    },
    NeverRun {
        lookup_only: bool,
        not_current: Option<f64>,
        queue_unknown: bool,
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
        let queue_unknown = || Ok(f.opt("queueUnknown", only_true)?.is_some());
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
                    queue_unknown: queue_unknown()?,
                }
            }
            3 => Standing::NeverRun {
                lookup_only: lookup_only()?,
                not_current: not_current()?,
                queue_unknown: queue_unknown()?,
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
                running_now: f.opt("runningNow", |v, w| {
                    let r = Fields::of(v, w)?;
                    Ok(RunningNow {
                        path: r.req("path", text)?,
                        others: r.req("others", number)?,
                    })
                })?,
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
