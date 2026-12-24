//! The snapshot values the tier and check texts read, as typed views decoded from `squeal_json`
//! values (`src/core/types/status.ts`, `check.ts`, `keys.ts`). A view holds the fields its text
//! reads, each with its JavaScript type: text as `JsString`, numbers as `f64`.

use squeal_json::{JsString, Value};

use crate::check::CheckId;
use crate::decode::{Decoded, Fields, list, number, one_of, only_true, text, texts};

/// `TestFileRef`: a test file and its project, `""` for the default one.
#[derive(Debug, Clone, PartialEq)]
pub struct TestFileRef {
    pub project: JsString,
    pub path: JsString,
}

impl TestFileRef {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(TestFileRef {
            project: f.req("project", text)?,
            path: f.req("path", text)?,
        })
    }
}

impl CheckId {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let project = f.req("project", text)?;
        let test_path = f.req("testPath", text)?;
        let kind = f.req("kind", |v, w| {
            one_of(v, w, &[("test", 0), ("file", 1), ("setup", 2)])
        })?;
        Ok(match kind {
            0 => CheckId::Test {
                project,
                test_path,
                full_name: f.req("fullName", text)?,
            },
            1 => CheckId::File { project, test_path },
            _ => CheckId::Setup { project, test_path },
        })
    }
}

/// `SlotWait`: why a slot wait waits, as its daemon recorded it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SlotWait {
    InUse,
    Free,
    Held,
    Turn,
}

impl SlotWait {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        use SlotWait::*;
        one_of(
            value,
            what,
            &[
                ("in use", InUse),
                ("free", Free),
                ("held", Held),
                ("turn", Turn),
            ],
        )
    }
}

/// `SlowTierWait`: what a lane's published wait waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneWait {
    Fast,
    Idle,
    Slot,
    Pool,
    Load,
}

impl LaneWait {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        use LaneWait::*;
        one_of(
            value,
            what,
            &[
                ("fast", Fast),
                ("idle", Idle),
                ("slot", Slot),
                ("pool", Pool),
                ("load", Load),
            ],
        )
    }
}

/// `SlowTierActivity`: a lane running files, or waiting.
#[derive(Debug, Clone, PartialEq)]
pub enum Activity {
    Running {
        path: JsString,
        paths: Option<Vec<JsString>>,
        since: f64,
        last_duration_ms: Option<f64>,
    },
    Waiting {
        wait: LaneWait,
        slot: Option<SlotWait>,
    },
}

impl Activity {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let kind = f.req("kind", |v, w| {
            one_of(v, w, &[("running", true), ("waiting", false)])
        })?;
        Ok(if kind {
            Activity::Running {
                path: f.req("path", text)?,
                paths: f.opt("paths", texts)?,
                since: f.req("since", number)?,
                last_duration_ms: f.nullable("lastDurationMs", number)?,
            }
        } else {
            Activity::Waiting {
                wait: f.req("for", LaneWait::decode)?,
                slot: f.opt("slot", SlotWait::decode)?,
            }
        })
    }
}

/// The fields `SlowTierState` and `GroupTierState` share.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub test_files: f64,
    pub current: f64,
    pub pending: f64,
    pub not_run: f64,
    pub current_at: Option<f64>,
    pub current_up_to: Option<f64>,
    pub activity: Option<Activity>,
    pub stop_wait_ms: Option<f64>,
    /// A running daemon did not tell its queue: `not_run` files may be queued (032-575).
    pub queue_unknown: bool,
}

impl Lane {
    /// What Squeal did with the files not run and not pending.
    pub fn not_queued(&self) -> &'static str {
        if self.queue_unknown {
            "may already have queued"
        } else {
            "has not queued"
        }
    }

    fn decode(f: &Fields<'_>) -> Decoded<Self> {
        Ok(Lane {
            test_files: f.req("testFiles", number)?,
            current: f.req("current", number)?,
            pending: f.req("pending", number)?,
            not_run: f.req("notRun", number)?,
            current_at: f.nullable("currentAt", number)?,
            current_up_to: f.opt("currentUpTo", number)?,
            activity: f.nullable("activity", Activity::decode)?,
            stop_wait_ms: f.opt("stopWaitMs", number)?,
            queue_unknown: f.opt("queueUnknown", only_true)?.is_some(),
        })
    }
}

/// `SlowTierState`.
#[derive(Debug, Clone, PartialEq)]
pub struct SlowTier {
    pub lane: Lane,
    pub max_holds: Option<f64>,
    pub pauses_only: Option<bool>,
}

impl SlowTier {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(SlowTier {
            lane: Lane::decode(&f)?,
            max_holds: f.opt("maxHolds", number)?,
            pauses_only: f.opt("pausesOnly", only_true)?,
        })
    }
}

/// `CheckMoment`: when a group's files run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    Edit,
    Pause,
    Stop,
    Commit,
    Manual,
}

impl Moment {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        use Moment::*;
        let names = [
            ("edit", Edit),
            ("pause", Pause),
            ("stop", Stop),
            ("commit", Commit),
            ("manual", Manual),
        ];
        one_of(value, what, &names)
    }
}

/// `GroupTierState`.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupTier {
    pub lane: Lane,
    pub name: JsString,
    pub at: Moment,
    pub after: Vec<JsString>,
    pub quiet_ms: f64,
    pub requested: Option<f64>,
    pub pending_outside: Option<Vec<JsString>>,
}

impl GroupTier {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(GroupTier {
            lane: Lane::decode(&f)?,
            name: f.req("name", text)?,
            at: f.req("at", Moment::decode)?,
            after: f.req("after", texts)?,
            quiet_ms: f.req("quietMs", number)?,
            requested: f.opt("requested", number)?,
            pending_outside: f.opt("pendingOutside", texts)?,
        })
    }
}

/// A `SlotHolder`'s kind (`src/core/types/standing.ts`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HolderKind {
    Live,
    Stale,
    Missing,
    Unreadable,
}

impl HolderKind {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        use HolderKind::*;
        let names = [
            ("live", Live),
            ("stale", Stale),
            ("missing", Missing),
            ("unreadable", Unreadable),
        ];
        one_of(value, what, &names)
    }
}

/// A `SlotHolder`'s fields `slotHeld` reads: its kind, its permits and `self`.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotHolder {
    pub kind: HolderKind,
    pub permits: f64,
    pub own: Option<bool>,
}

/// `SlowSlotHolders`.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotHolders {
    pub permits: f64,
    pub holders: Vec<SlotHolder>,
}

impl SlotHolders {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let holder = |v: &Value, w: &str| {
            let h = Fields::of(v, w)?;
            Ok(SlotHolder {
                kind: h.req("kind", HolderKind::decode)?,
                permits: h.req("permits", number)?,
                own: h.opt("self", only_true)?,
            })
        };
        Ok(SlotHolders {
            permits: f.req("permits", number)?,
            holders: f.req("holders", |v, w| list(v, w, holder))?,
        })
    }
}

/// `DaemonLiveness["state"]`: whether a daemon is validating.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonState {
    Alive,
    Down,
}

impl DaemonState {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        one_of(value, what, &[("alive", Self::Alive), ("down", Self::Down)])
    }
}

/// The `StatusHeader` fields the tier lines read, with the slot's holders status read.
#[derive(Debug, Clone, PartialEq)]
pub struct TierHeader {
    pub revision: f64,
    /// `header.daemon?.state`.
    pub daemon_state: Option<DaemonState>,
    pub slow_tier: Option<SlowTier>,
    pub group_tiers: Option<Vec<GroupTier>>,
    pub slow_slot: Option<SlotHolders>,
}

impl TierHeader {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let state = |v: &Value, w: &str| Fields::of(v, w)?.req("state", DaemonState::decode);
        Ok(TierHeader {
            revision: f.req("revision", number)?,
            daemon_state: f.opt("daemon", state)?,
            slow_tier: f.opt("slowTier", SlowTier::decode)?,
            group_tiers: f.opt("groupTiers", |v, w| list(v, w, GroupTier::decode))?,
            slow_slot: f.opt("slowSlot", SlotHolders::decode)?,
        })
    }

    /// `header.daemon?.state === "down"`: no daemon is validating.
    pub fn late(&self) -> bool {
        self.daemon_state == Some(DaemonState::Down)
    }
}

/// `SlowPendingCounts`' fields `slowAffectedText` reads.
#[derive(Debug, Clone, PartialEq)]
pub struct SlowPending {
    pub test_files: f64,
    pub files: Option<Vec<TestFileRef>>,
}

impl SlowPending {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(SlowPending {
            test_files: f.req("testFiles", number)?,
            files: f.opt("files", |v, w| list(v, w, TestFileRef::decode))?,
        })
    }
}
