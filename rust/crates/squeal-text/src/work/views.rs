//! The snapshot fields the work lines read (`StatusSnapshot`, `src/core/types/status.ts` and
//! `standing.ts`), as typed views decoded once: holds, the slow slot's holders, the outstanding
//! groups, the checkpoint in progress, pending retries, focused runs and the pending files.

use squeal_json::{JsString, Value};

use crate::daemon::Daemon;
use crate::decode::{Decoded, Fields, boolean, list, number, one_of, text, texts};
use crate::detail::checks::failed_runners;
use crate::retry_views::{HoldWait, RetryReason};
use crate::views::TestFileRef;
use crate::work::focused_views::{Focused, PendingTestFiles};
use crate::work::standing::{STANDING_KINDS, Standing, flag, kind_of};

/// `StatusHold`: a hold on the worktree's validation.
#[derive(Debug, Clone, PartialEq)]
pub enum Hold {
    Merge {
        since: f64,
        paths: Vec<JsString>,
        path_count: f64,
    },
    Command(CommandHold),
    /// `squeal.config.json` does not load, so no engine can run a test (032-908). Only the hooks
    /// say it as a hold; status has its config problem line.
    Settings {
        reason: JsString,
        /// Only a group is held for manual runs (032-1123).
        partial: bool,
    },
}

/// `StatusHold` with `cause: "command"`.
#[derive(Debug, Clone, PartialEq)]
pub struct CommandHold {
    pub since: f64,
    pub command: JsString,
    pub pid: Option<f64>,
    pub until: f64,
    pub gone: bool,
    pub expired: bool,
    /// `placement === "remote"`; `None` when not recorded.
    pub remote: Option<bool>,
    pub remote_machine_id: Option<JsString>,
}

impl Hold {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        if value["cause"] == "settings" {
            let reason = f.req("reason", text)?;
            let partial = f.opt("partial", boolean)?.unwrap_or(false);
            return Ok(Hold::Settings { reason, partial });
        }
        let causes = [("merge", true), ("command", false)];
        if f.req("cause", |v, w| one_of(v, w, &causes))? {
            // `revision` is part of the type; no text reads it, but a wrong type still fails.
            f.req("revision", number)?;
            return Ok(Hold::Merge {
                since: f.req("since", number)?,
                paths: f.req("paths", texts)?,
                path_count: f.req("pathCount", number)?,
            });
        }
        let placements = [("local", false), ("remote", true)];
        Ok(Hold::Command(CommandHold {
            since: f.req("since", number)?,
            command: f.req("command", text)?,
            pid: f.nullable("pid", number)?,
            until: f.req("until", number)?,
            gone: flag(&f, "gone")?,
            expired: flag(&f, "expired")?,
            remote: f.opt("placement", |v, w| one_of(v, w, &placements))?,
            remote_machine_id: f.opt("remoteMachineId", text)?,
        }))
    }
}

/// A `SlotHolder` of kind `live` or `stale`: a permit's holder as its lock file records it.
#[derive(Debug, Clone, PartialEq)]
pub struct SlotHolding {
    pub live: bool,
    pub permits: f64,
    pub pid: f64,
    pub worktree_id: JsString,
    pub root: Option<JsString>,
    pub own: bool,
    pub held_ms: f64,
    pub running: Option<Vec<JsString>>,
    pub pending: Option<f64>,
}

/// `SlotHolder`: a holder, or a permit whose record is missing or unreadable.
#[derive(Debug, Clone, PartialEq)]
pub enum Holder {
    Holds(SlotHolding),
    Missing { permits: f64 },
    Unreadable { permits: f64 },
}

impl Holder {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let permits = f.req("permits", number)?;
        Ok(
            match kind_of(&f, &["live", "stale", "missing", "unreadable"])? {
                2 => Holder::Missing { permits },
                3 => Holder::Unreadable { permits },
                kind => {
                    // `since` is part of the type; the texts read `heldMs`, measured at the read.
                    f.req("since", number)?;
                    Holder::Holds(SlotHolding {
                        live: kind == 0,
                        permits,
                        pid: f.req("pid", number)?,
                        worktree_id: f.req("worktreeId", text)?,
                        root: f.nullable("root", text)?,
                        own: flag(&f, "self")?,
                        held_ms: f.req("heldMs", number)?,
                        running: f.opt("running", texts)?,
                        pending: f.opt("pending", number)?,
                    })
                }
            },
        )
    }

    pub fn permits(&self) -> f64 {
        match self {
            Holder::Holds(h) => h.permits,
            Holder::Missing { permits } | Holder::Unreadable { permits } => *permits,
        }
    }
}

/// `SlowSlotHolders`, every field of each holder (`views::SlotHolders` holds the subset the
/// tier line reads).
#[derive(Debug, Clone, PartialEq)]
pub struct HeldSlot {
    pub permits: f64,
    pub holders: Vec<Holder>,
}

impl HeldSlot {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(HeldSlot {
            permits: f.req("permits", number)?,
            holders: f.req("holders", |v, w| list(v, w, Holder::decode))?,
        })
    }
}

/// `RetryWait`: a queued retry running, or what holds it.
#[derive(Debug, Clone, PartialEq)]
pub enum RetryWaits {
    Running { since: f64 },
    Held(HoldWait),
}

impl RetryWaits {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        if f.req("kind", text)? == "running" {
            return Ok(RetryWaits::Running {
                since: f.req("since", number)?,
            });
        }
        HoldWait::decode(value, what).map(RetryWaits::Held)
    }
}

/// `OutstandingStanding` `retry`: a retry asked and not ended.
#[derive(Debug, Clone, PartialEq)]
pub struct RetryStanding {
    pub reason: RetryReason,
    pub no_result: bool,
    pub running_since: Option<f64>,
    pub elsewhere: bool,
    pub waits: Option<RetryWaits>,
}

/// `OutstandingStanding`: a `Standing`, the listing, or a pending retry.
#[derive(Debug, Clone, PartialEq)]
pub enum Outstanding {
    Standing(Standing),
    Listing,
    Retry(RetryStanding),
}

impl Outstanding {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let mut names = STANDING_KINDS.to_vec();
        names.extend(["listing", "retry"]);
        let kind = kind_of(&f, &names)?;
        if kind < STANDING_KINDS.len() {
            return Standing::decode_kind(&f, kind).map(Outstanding::Standing);
        }
        if kind == STANDING_KINDS.len() {
            return Ok(Outstanding::Listing);
        }
        Ok(Outstanding::Retry(RetryStanding {
            reason: f.req("reason", RetryReason::decode)?,
            no_result: f.req("noResult", boolean)?,
            running_since: f.nullable("runningSince", number)?,
            elsewhere: f.req("elsewhere", boolean)?,
            waits: f.opt("waits", RetryWaits::decode)?,
        }))
    }
}

/// `OutstandingGroup`.
#[derive(Debug, Clone, PartialEq)]
pub struct OutstandingGroup {
    pub standing: Outstanding,
    pub files: Vec<TestFileRef>,
}

impl OutstandingGroup {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(OutstandingGroup {
            standing: f.req("standing", Outstanding::decode)?,
            files: f.req("files", |v, w| list(v, w, TestFileRef::decode))?,
        })
    }
}

/// `CheckpointInProgress`, the fields the checkpoint line reads.
#[derive(Debug, Clone, PartialEq)]
pub struct Checkpoint {
    /// `kind === "run-all"`; else `"baseline"`.
    pub run_all: bool,
    pub revision: f64,
    pub started_at: f64,
    pub done: f64,
    pub total: f64,
}

impl Checkpoint {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let kinds = [("run-all", true), ("baseline", false)];
        Ok(Checkpoint {
            run_all: f.req("kind", |v, w| one_of(v, w, &kinds))?,
            revision: f.req("revision", number)?,
            started_at: f.req("startedAt", number)?,
            done: f.req("done", number)?,
            total: f.req("total", number)?,
        })
    }
}

/// `PendingRetry`, the fields the gate's times read.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingRetry {
    pub test_file: TestFileRef,
    pub gate_closed_at: Option<f64>,
}

/// `PendingRetries`.
#[derive(Debug, Clone, PartialEq)]
pub struct PendingRetries {
    pub retries: Vec<PendingRetry>,
    pub load_average: Option<f64>,
    pub cpus: f64,
}

impl PendingRetries {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let retry = |v: &Value, w: &str| {
            let r = Fields::of(v, w)?;
            Ok(PendingRetry {
                test_file: r.req("testFile", TestFileRef::decode)?,
                gate_closed_at: r.opt("gateClosedAt", number)?,
            })
        };
        Ok(PendingRetries {
            retries: f.req("retries", |v, w| list(v, w, retry))?,
            load_average: f.nullable("loadAverage", number)?,
            cpus: f.req("cpus", number)?,
        })
    }
}

/// The `StatusSnapshot` fields the work lines read.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkSnapshot {
    pub revision: f64,
    pub daemon: Daemon,
    pub holds: Option<Vec<Hold>>,
    pub runner_part_pending: Option<bool>,
    pub listing_runners: Option<Vec<JsString>>,
    pub test_files_listed: Option<bool>,
    /// A runner has no listing because it failed (003-52).
    pub failed_runner: bool,
    pub outstanding: Option<Vec<OutstandingGroup>>,
    pub checkpoint: Option<Checkpoint>,
    pub pending_retries: Option<PendingRetries>,
    pub focused: Option<Vec<Focused>>,
    pub pending_test_files: Option<PendingTestFiles>,
    pub slow_slot: Option<HeldSlot>,
}

impl WorkSnapshot {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(WorkSnapshot {
            revision: f.req("revision", number)?,
            daemon: f.req("daemon", Daemon::decode)?,
            holds: f.opt("holds", |v, w| list(v, w, Hold::decode))?,
            runner_part_pending: f.opt("runnerPartPending", boolean)?,
            listing_runners: f.opt("listingRunners", texts)?,
            test_files_listed: f.opt("testFilesListed", boolean)?,
            failed_runner: failed_runners(&f)?.is_some(),
            outstanding: f.opt("outstanding", |v, w| list(v, w, OutstandingGroup::decode))?,
            checkpoint: f.opt("checkpoint", Checkpoint::decode)?,
            pending_retries: f.opt("pendingRetries", PendingRetries::decode)?,
            focused: f.opt("focused", |v, w| list(v, w, Focused::decode))?,
            pending_test_files: f.opt("pendingTestFiles", PendingTestFiles::decode)?,
            slow_slot: f.opt("slowSlot", HeldSlot::decode)?,
        })
    }
}
