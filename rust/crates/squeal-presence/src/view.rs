//! Status's view of daemon presence (`statusView` in `src/core/presence/views.ts`): the
//! heartbeat, a stop by request, then a start, death or stopping, a late heartbeat, and a slow or
//! stopped start. Status reads no rest. [`DaemonView::to_json`] is the payload's `daemon`, its
//! properties in the order TypeScript's spreads add them.

use squeal_json::{JsString, Object, Value};
use squeal_store::StoreError;
use squeal_store::repos::DaemonLiveness;

use crate::DAEMON_START_SLOW_MS;
use crate::decide::Presence;
use crate::marks::DaemonStart;
use crate::stored::InFlightRun;

/// Row 011-34: the recorded daemon stopping (`DaemonStopping`).
#[derive(Debug, Clone, PartialEq)]
pub struct Stopping {
    pub from: JsString,
    pub since: f64,
    /// With a handoff claim for it: the version that follows and the claim's bound.
    pub to: Option<(JsString, f64)>,
    pub overdue: bool,
}

/// Row 011-140: an alive daemon that registered older than the claim it ended (`DaemonShort`).
#[derive(Debug, Clone, PartialEq)]
pub struct Short {
    pub of: JsString,
    pub version: JsString,
    pub claimed: JsString,
    pub since: f64,
}

/// Which mark says a daemon starts: `start`, a daemon holds the lock; `spawn`, a hook spawned one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMark {
    Start,
    Spawn,
}

/// A start the marks say (`MarkedStart`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MarkedStart {
    pub since: f64,
    pub mark: StartMark,
}

/// A daemon whose heartbeat is down, with what status says beside it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Down {
    pub since: Option<i64>,
    pub stopped: bool,
    pub until_start: bool,
    pub stopping: Option<Stopping>,
    pub starting: Option<MarkedStart>,
    pub died: Option<Vec<InFlightRun>>,
    /// The late heartbeat's age.
    pub heartbeat_late: Option<f64>,
    pub start_slow: bool,
    pub start_stopped: bool,
    /// 032-393: when this worktree's serving engine last committed its
    /// registration (private, Rust only). It ends a consumer's told-start
    /// grace and nothing else: never `since`, JSON, liveness or validation.
    pub serving: Option<i64>,
}

/// `DaemonLiveness` as status says it.
#[derive(Debug, Clone, PartialEq)]
pub enum DaemonView {
    Alive {
        last_heartbeat_at: i64,
        stopping: Option<Stopping>,
        short: Option<Short>,
        /// When the late change feed delivered its last batch.
        late: Option<f64>,
    },
    Down(Down),
}

impl DaemonView {
    pub fn is_alive(&self) -> bool {
        matches!(self, DaemonView::Alive { .. })
    }

    /// The daemon's stopping, alive or down.
    pub fn stopping(&self) -> Option<&Stopping> {
        match self {
            DaemonView::Alive { stopping, .. } => stopping.as_ref(),
            DaemonView::Down(down) => down.stopping.as_ref(),
        }
    }

    /// The JSON payload's `daemon`.
    pub fn to_json(&self) -> Value {
        let mut o = Object::new();
        match self {
            DaemonView::Alive {
                last_heartbeat_at,
                stopping,
                short,
                late,
            } => {
                o.insert("state", "alive");
                o.insert("lastHeartbeatAt", *last_heartbeat_at);
                if let Some(stopping) = stopping {
                    o.insert("stopping", stopping_json(stopping));
                }
                if let Some(short) = short {
                    let mut s = Object::new();
                    s.insert("of", &short.of);
                    s.insert("version", &short.version);
                    s.insert("claimed", &short.claimed);
                    s.insert("since", short.since);
                    o.insert("short", s);
                }
                if let Some(since) = late {
                    o.insert("late", Object::from_iter([("since", *since)]));
                }
            }
            DaemonView::Down(d) => down_json(&mut o, d),
        }
        Value::Object(o)
    }
}

fn down_json(o: &mut Object, d: &Down) {
    o.insert("state", "down");
    o.insert("since", d.since);
    if d.stopped {
        o.insert("stopped", true);
        if d.until_start {
            o.insert("untilStart", true);
        }
    }
    if let Some(stopping) = &d.stopping {
        o.insert("stopping", stopping_json(stopping));
    }
    if let Some(start) = d.starting {
        o.insert("startingSince", start.since);
        let mark = match start.mark {
            StartMark::Start => "start",
            StartMark::Spawn => "spawn",
        };
        o.insert("startMark", mark);
    }
    if let Some(runs) = &d.died {
        let runs: Vec<Value> = runs.iter().map(run_json).collect();
        o.insert("died", Object::from_iter([("runs", runs)]));
    }
    if let Some(age) = d.heartbeat_late {
        o.insert("heartbeatLate", Object::from_iter([("ageMs", age)]));
    }
    if d.start_slow {
        o.insert("startSlow", true);
    }
    if d.start_stopped {
        o.insert("startStopped", true);
    }
}

fn stopping_json(s: &Stopping) -> Object {
    let mut o = Object::new();
    o.insert("from", &s.from);
    o.insert("since", s.since);
    if let Some((to, bound_at)) = &s.to {
        o.insert("to", to);
        o.insert("boundAt", *bound_at);
    }
    o.insert("overdue", s.overdue);
    o
}

fn run_json(run: &InFlightRun) -> Value {
    let mut o = Object::new();
    o.insert("id", run.id.as_str());
    o.insert("revision", run.revision);
    o.insert("testFiles", run.test_files.clone());
    Value::Object(o)
}

/// `statusView`.
pub fn status_view(p: &Presence<'_>) -> Result<DaemonView, StoreError> {
    let since = match p.heartbeat() {
        DaemonLiveness::Alive { last_heartbeat_at } => {
            return Ok(DaemonView::Alive {
                last_heartbeat_at,
                stopping: p.stopping()?.cloned(),
                short: p.short()?.cloned(),
                late: p.late()?,
            });
        }
        DaemonLiveness::Down { since } => since,
    };
    let mut d = Down {
        since,
        ..Down::default()
    };
    if p.stopped()? {
        d.stopped = true;
        d.until_start = p.stop()?.is_some_and(|mark| mark.until_start);
    }
    with_record_facts(p, &mut d)?;
    d.heartbeat_late = p.heartbeat_late()?;
    if let Some(MarkedStart {
        since,
        mark: StartMark::Start,
    }) = d.starting
    {
        if matches!(p.marks(), Some(DaemonStart::Locked { stopped: true, .. })) {
            d.start_stopped = true;
        } else if p.at - since > DAEMON_START_SLOW_MS {
            d.start_slow = true;
        }
    }
    Ok(DaemonView::Down(d))
}

/// `withRecordFacts`: with no record, a handoff under way, else a start the marks say; with
/// one, a start marked in its place, else its death when its shutdown never began, else its
/// stopping.
fn with_record_facts(p: &Presence<'_>, d: &mut Down) -> Result<(), StoreError> {
    if p.record().is_none() {
        if let Some(stopping) = p.stopping()? {
            d.stopping = Some(stopping.clone());
            return Ok(());
        }
        if d.stopped || d.starting.is_some() {
            return Ok(());
        }
        d.starting = p.start()?;
        return Ok(());
    }
    if !p.shut_down()? {
        if d.starting.is_some() {
            return Ok(());
        }
        if let Some(start) = p.start()? {
            d.starting = Some(start);
            return Ok(());
        }
        d.died = p.died()?.map(<[InFlightRun]>::to_vec);
        return Ok(());
    }
    if let Some(start) = p.start()? {
        d.starting = Some(start);
        return Ok(());
    }
    d.stopping = p.stopping()?.cloned();
    Ok(())
}
