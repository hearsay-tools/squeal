//! `flags.ts`' rules of a daemon's life: `older` and its information state, `hung`, the exit
//! rules (`past-departure`, `past-idle`, `past-unused`, `draining`) and `dead-consumer`.

use squeal_json::{JsString, number};
use squeal_policy::status::is_newer_version;

use crate::model::discover::FoundDaemon;
use crate::model::discover::antigravity_installed;
use crate::model::path::dirname;
use crate::model::work::{DaemonWork, Phase, heartbeat_fresh};

use super::flags::{FlagContext, Older, pid_text};
use super::installed::{claude_loaded, codex_runtime_version};
use super::units::sentence_duration;

/// C9: a departure grace of 3 s and a check of 5 s at most, so a minute is past any.
const DEPARTURE_MS: f64 = 60_000.0;
/// `HEARTBEAT_GRACE_INTERVALS` (`presence/heartbeat.ts`).
const GRACE_INTERVALS: f64 = 2.0;

/// `lifeOf`'s result.
pub(super) struct Life {
    pub flag: Option<(&'static str, String)>,
    pub state: Option<String>,
    pub drain_left: Option<f64>,
}

const NONE: Life = Life {
    flag: None,
    state: None,
    drain_left: None,
};

fn lossy(text: &JsString) -> String {
    text.to_string_lossy().into_owned()
}

/// `olderOf`: `None` when it is not older, or cannot be told.
pub(super) fn older_of(
    c: &FlagContext<'_, '_>,
    d: &FoundDaemon,
    work: Option<&DaemonWork>,
) -> Option<Older> {
    let version = d.version.as_deref()?;
    let (newest, where_) = installed_of(c, d)?;
    let harness = d.harness.as_deref().unwrap_or("null");
    let pid = pid_text(d.row.pid);
    let Some(newest) = newest else {
        c.name(
            format!("daemon {pid} flag older"),
            format!("no installed {harness} version can be read under {where_}"),
        );
        return None;
    };
    if !is_newer_version(&newest, version) {
        return None;
    }
    let consumers = work.map_or(&[][..], |w| &w.consumers[..]);
    let old: Vec<_> = consumers
        .iter()
        .filter(|x| {
            x.version
                .as_ref()
                .is_none_or(|v| is_newer_version(&newest, &lossy(v)))
        })
        .collect();
    if let Some(holder) = old.iter().find(|x| x.alive == Some(true))
        && let Some(h) = &holder.harness
    {
        return Some(Older::State(format!(
            "older (session {} holds it)",
            pid_text(h.pid)
        )));
    }
    if old.iter().any(|x| x.alive.is_none() && x.harness.is_some()) {
        let why =
            "a consumer of an older version has a harness process this PID namespace cannot see";
        c.name(format!("daemon {pid} flag older"), why);
        return None;
    }
    Some(Older::Flag(format!(
        "version {version}; {harness} installs {newest}"
    )))
}

/// `installedOf`: the version its harness installs now (`None`: none can be read) and where it
/// is read; `None` for no such install.
fn installed_of(c: &FlagContext<'_, '_>, d: &FoundDaemon) -> Option<(Option<String>, String)> {
    if let Some((manifest, version)) = antigravity_installed(&d.script) {
        return Some((version.map(|v| lossy(&v)), dirname(&manifest).to_owned()));
    }
    let (plugins, marketplace) = (d.plugins.as_deref()?, d.marketplace.as_deref()?);
    let newest = if d.harness.as_deref() == Some("claude") {
        claude_loaded(plugins, marketplace, d.root.as_deref())
    } else {
        codex_runtime_version(plugins, marketplace, c.node)
    };
    Some((newest, plugins.to_owned()))
}

/// D7 `hung`: serving, with a heartbeat past two intervals, on both readings.
pub(super) fn hung_of(c: &FlagContext<'_, '_>, d: &FoundDaemon) -> Option<String> {
    let model = c.model;
    let mut age = 0.0;
    for reading in [&model.first, &model.second] {
        let work = reading.work.get(d.row.pid);
        let record = work.and_then(|w| w.record.as_ref())?;
        if c.phase(d, work, model.now) != Phase::Serving {
            return None;
        }
        // `heartbeatLateBy`: its age once past its grace.
        if heartbeat_fresh(record, model.now) {
            return None;
        }
        age = model.now - record.heartbeat_at;
    }
    Some(format!(
        "its heartbeat is {} old on both samples, past two intervals",
        sentence_duration(age)
    ))
}

/// The departure after the daemon's own start, while no consumer is registered.
fn own_departure(work: &DaemonWork) -> Option<f64> {
    let record = work.record.as_ref()?;
    if !work.consumers.is_empty() {
        return None;
    }
    work.departed_at.filter(|d| *d >= record.started_at)
}

/// `drainLeftMs`: while `work` drains, the time left until `daemon.idleExitMinutes` after its own
/// last departure.
fn drain_left_ms(work: &DaemonWork, now: f64) -> Option<f64> {
    let departed = own_departure(work)?;
    if work.slow_waiting != Some(true) && work.checkpoints.is_empty() {
        return None;
    }
    let left = departed + work.settings.idle_exit_minutes * 60_000.0 - now;
    (left > 0.0).then_some(left)
}

/// `lifeOf`: D7 `past-departure`, `past-idle`, `past-unused` and `draining`, by the daemon's
/// own exit rules.
pub(super) fn life_of(
    c: &FlagContext<'_, '_>,
    pid: f64,
    work: &DaemonWork,
    interval_ms: f64,
) -> Life {
    let now = c.model.now;
    let grace = GRACE_INTERVALS * interval_ms;
    let settings = &work.settings;
    let idle_ms = settings.idle_exit_minutes * 60_000.0;
    let unused_ms = settings.unused_exit_minutes * 60_000.0;
    let (idle, unused) = (
        number(settings.idle_exit_minutes),
        number(settings.unused_exit_minutes),
    );
    let flag = |flag, reason| Life {
        flag: Some((flag, reason)),
        state: None,
        drain_left: None,
    };
    if let Some(departed) = own_departure(work) {
        let since = now - departed;
        if let Some(left) = drain_left_ms(work, now) {
            return Life {
                flag: None,
                state: Some(format!(
                    "draining {}m left",
                    number((left / 60_000.0).ceil())
                )),
                drain_left: Some(left),
            };
        }
        let drains = work.slow_waiting == Some(true) || !work.checkpoints.is_empty();
        if !drains && work.slow_waiting.is_none() {
            c.name(
                format!("daemon {} flag past-departure", pid_text(pid)),
                "its slow-tier row cannot be read",
            );
            return NONE;
        }
        if drains && since > idle_ms + grace {
            let reason = format!(
                "its last session left {} ago, and its drain is past daemon.idleExitMinutes ({idle})",
                sentence_duration(since)
            );
            return flag("past-departure", reason);
        }
        if !drains && since > DEPARTURE_MS {
            let reason = format!(
                "its last session left {} ago, and no slow work is left",
                sentence_duration(since)
            );
            return flag("past-departure", reason);
        }
        return NONE;
    }
    let consumers = work.consumers.len();
    let rule = if consumers == 0 {
        "past-idle"
    } else {
        "past-unused"
    };
    let Some(last) = work.last_use else {
        c.name(
            format!("daemon {} flag {rule}", pid_text(pid)),
            "its daemon records no last use: a release before D9 (D9)",
        );
        return NONE;
    };
    if consumers == 0 {
        let quiet = now - last.active_at;
        if quiet <= idle_ms + grace {
            return NONE;
        }
        let reason = format!(
            "no consumer, and no request for {}, past daemon.idleExitMinutes ({idle})",
            sentence_duration(quiet)
        );
        return flag("past-idle", reason);
    }
    let quiet = now - last.used_at;
    if quiet <= unused_ms + grace {
        return NONE;
    }
    let who = if consumers == 1 {
        "1 consumer".to_owned()
    } else {
        format!("{consumers} consumers")
    };
    let reason = format!(
        "{who}, and no edit, run, wait or request for {}, past daemon.unusedExitMinutes ({unused})",
        sentence_duration(quiet)
    );
    flag("past-unused", reason)
}

/// D7 `dead-consumer`: a consumer whose harness process is gone on both readings, kept past a
/// heartbeat between them.
pub(super) fn dead_consumers(c: &FlagContext<'_, '_>, pid: f64) -> Vec<String> {
    let model = c.model;
    let (Some(first), Some(second)) = (model.first.work.get(pid), model.second.work.get(pid))
    else {
        return Vec::new();
    };
    let (Some(a), Some(b)) = (&first.record, &second.record) else {
        return Vec::new();
    };
    let beat = b.heartbeat_at > a.heartbeat_at;
    let mut reasons = Vec::new();
    for x in &second.consumers {
        let Some(h) = &x.harness else { continue };
        let Some(alive) = x.alive else {
            c.name(
                format!("daemon {} flag dead-consumer", pid_text(pid)),
                format!(
                    "consumer {}: its harness process {} is in another PID namespace",
                    x.session_id,
                    pid_text(h.pid)
                ),
            );
            continue;
        };
        let before = first
            .consumers
            .iter()
            .find(|y| y.session_id == x.session_id && y.agent_id == x.agent_id);
        if alive || before.and_then(|y| y.alive) != Some(false) || !beat {
            continue;
        }
        reasons.push(format!(
            "consumer {}: its harness process {} is gone, and the heartbeat between the samples kept it",
            x.session_id,
            pid_text(h.pid)
        ));
    }
    reasons
}
