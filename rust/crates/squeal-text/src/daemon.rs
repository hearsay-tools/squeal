//! What every status text says of the daemon (spec 032, row 032-19, shared with row 032-21):
//! its liveness as a typed view (`DaemonLiveness`, `src/core/types/status.ts`), and the texts
//! of `src/core/status/died.ts`, `src/core/status/stopping.ts`, the daemon helpers of
//! `src/core/status/status-detail.ts` (`ageText`, `untilStartText`, `holdAcrossEditsText`,
//! `lateHeartbeatDetail`, `startStoppedText`) and `stopOf` (`src/core/presence/views.ts`).
//!
//! `new Date(t).toISOString()` throws a `RangeError` for a time value out of range; the texts
//! that print one return [`InvalidTime`] there, for the caller to pass up as TypeScript's
//! throw leaves the renderer.

use squeal_json::{JsString, Value};
use squeal_zone::iso::iso_string;

pub use squeal_zone::iso::InvalidTime;

use crate::decode::{Decoded, Fields, boolean, list, number, one_of, only_true, text};
use crate::js;
use crate::js::{js_round, num};
use crate::views::TestFileRef;
use crate::words::duration_text;

/// `DaemonStopping`: a daemon whose shutdown began, with the version it hands over to.
#[derive(Debug, Clone, PartialEq)]
pub struct Stopping {
    pub from: JsString,
    pub since: f64,
    pub to: Option<JsString>,
    pub overdue: bool,
}

impl Stopping {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        Ok(Stopping {
            from: f.req("from", text)?,
            since: f.req("since", number)?,
            to: f.opt("to", text)?,
            overdue: f.req("overdue", boolean)?,
        })
    }
}

/// `DaemonShort`: a handoff that ended short of its claim.
#[derive(Debug, Clone, PartialEq)]
pub struct Short {
    pub version: JsString,
    pub claimed: JsString,
    pub since: f64,
}

impl Short {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        // `of` is part of the type; no text reads it, but a wrong type still fails.
        f.req("of", text)?;
        Ok(Short {
            version: f.req("version", text)?,
            claimed: f.req("claimed", text)?,
            since: f.req("since", number)?,
        })
    }
}

/// `InFlightRun`: a run a dead daemon left open.
#[derive(Debug, Clone, PartialEq)]
pub struct InFlightRun {
    pub id: JsString,
    pub revision: f64,
    pub test_files: Vec<TestFileRef>,
}

/// `DaemonDeath`: the runs open when a daemon died without shutting down.
#[derive(Debug, Clone, PartialEq)]
pub struct Death {
    pub runs: Vec<InFlightRun>,
}

impl Death {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let run = |v: &Value, w: &str| {
            let f = Fields::of(v, w)?;
            Ok(InFlightRun {
                id: f.req("id", text)?,
                revision: f.req("revision", number)?,
                test_files: f.req("testFiles", |v, w| list(v, w, TestFileRef::decode))?,
            })
        };
        Ok(Death {
            runs: Fields::of(value, what)?.req("runs", |v, w| list(v, w, run))?,
        })
    }
}

/// `DaemonLiveness["startMark"]`: which mark says a down daemon starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartMark {
    Start,
    Spawn,
}

/// The `alive` side of `DaemonLiveness`.
#[derive(Debug, Clone, PartialEq)]
pub struct Alive {
    pub last_heartbeat_at: f64,
    pub stopping: Option<Stopping>,
    pub short: Option<Short>,
    /// `late.since`: the change feed is late since then.
    pub late: Option<f64>,
}

/// The `down` side of `DaemonLiveness`. The fields TypeScript types as the literal `true` are
/// `bool` here: `false` fails the decode, and absent reads `false`.
#[derive(Debug, Clone, PartialEq)]
pub struct Down {
    pub since: Option<f64>,
    pub stopping: Option<Stopping>,
    pub starting_since: Option<f64>,
    pub start_mark: Option<StartMark>,
    pub start_slow: bool,
    pub start_stopped: bool,
    pub resting: bool,
    pub stopped: bool,
    pub until_start: bool,
    pub died: Option<Death>,
    /// `heartbeatLate.ageMs`.
    pub heartbeat_late: Option<f64>,
}

/// `DaemonLiveness`.
#[derive(Debug, Clone, PartialEq)]
pub enum Daemon {
    Alive(Alive),
    Down(Down),
}

impl Daemon {
    pub fn decode(value: &Value, what: &str) -> Decoded<Self> {
        let f = Fields::of(value, what)?;
        let alive = f.req("state", |v, w| {
            one_of(v, w, &[("alive", true), ("down", false)])
        })?;
        let since_of = |v: &Value, w: &str| Fields::of(v, w)?.req("since", number);
        if alive {
            return Ok(Daemon::Alive(Alive {
                last_heartbeat_at: f.req("lastHeartbeatAt", number)?,
                stopping: f.opt("stopping", Stopping::decode)?,
                short: f.opt("short", Short::decode)?,
                late: f.opt("late", since_of)?,
            }));
        }
        let flag =
            |key: &str| Ok::<_, crate::decode::DecodeError>(f.opt(key, only_true)?.is_some());
        let mark = |v: &Value, w: &str| {
            one_of(
                v,
                w,
                &[("start", StartMark::Start), ("spawn", StartMark::Spawn)],
            )
        };
        let age = |v: &Value, w: &str| Fields::of(v, w)?.req("ageMs", number);
        Ok(Daemon::Down(Down {
            since: f.nullable("since", number)?,
            stopping: f.opt("stopping", Stopping::decode)?,
            starting_since: f.opt("startingSince", number)?,
            start_mark: f.opt("startMark", mark)?,
            start_slow: flag("startSlow")?,
            start_stopped: flag("startStopped")?,
            resting: flag("resting")?,
            stopped: flag("stopped")?,
            until_start: flag("untilStart")?,
            died: f.opt("died", Death::decode)?,
            heartbeat_late: f.opt("heartbeatLate", age)?,
        }))
    }

    /// `daemon.stopping`, alive or down.
    pub fn stopping(&self) -> Option<&Stopping> {
        match self {
            Daemon::Alive(a) => a.stopping.as_ref(),
            Daemon::Down(d) => d.stopping.as_ref(),
        }
    }

    /// `daemon.state === "alive"`.
    pub fn is_alive(&self) -> bool {
        matches!(self, Daemon::Alive(_))
    }
}

/// `stopOf`'s answer: a stop by request that holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stop {
    UntilStart,
    UntilEdit,
}

/// `stopOf(live)` (`src/core/presence/views.ts`): a down daemon stopped by request while no
/// start is current, `--until-start` or until the next edit; `None` otherwise.
pub fn stop_of(live: Option<&Daemon>) -> Option<Stop> {
    match live {
        Some(Daemon::Down(d)) if d.stopped && d.starting_since.is_none() => {
            Some(if d.until_start {
                Stop::UntilStart
            } else {
                Stop::UntilEdit
            })
        }
        _ => None,
    }
}

/// `AGE_HOURS_FROM_MS`: from two hours an age is said in hours.
const AGE_HOURS_FROM_MS: f64 = 2.0 * 3_600_000.0;

/// `ageText(ms)`: `durationText` below two hours, `2 h` from then.
pub fn age_text(ms: f64) -> String {
    if ms < AGE_HOURS_FROM_MS {
        duration_text(ms)
    } else {
        format!("{} h", num(js_round(ms / 3_600_000.0)))
    }
}

/// `holdAcrossEditsText(command)`.
pub fn hold_across_edits_text(command: &JsString) -> JsString {
    js![
        "For a manual run across edits, `",
        command,
        " hold -- <command>` holds validation until the command exits."
    ]
}

/// `untilStartText(command)`.
pub fn until_start_text(command: &JsString) -> JsString {
    js![
        "stopped until `",
        command,
        " start` (`",
        command,
        " stop --until-start`)"
    ]
}

/// `lateHeartbeatDetail(late, since)`: the late heartbeat's age and, with `since`, its time.
pub fn late_heartbeat_detail(age_ms: f64, since: Option<f64>) -> Result<String, InvalidTime> {
    let at = match since {
        None => String::new(),
        Some(t) => format!(", at {}", iso_string(t)?),
    };
    Ok(format!(
        "the last one was {} ago{at}; the daemon may be busy or stopped",
        age_text(age_ms)
    ))
}

/// `startStoppedText(since)` with its default clock, `toISOString`.
pub fn start_stopped_text(since: Option<f64>) -> Result<String, InvalidTime> {
    let at = match since {
        None => String::new(),
        Some(t) => format!(" since {}", iso_string(t)?),
    };
    Ok(format!(
        "a daemon has been starting{at}, and it may be stopped: no results come until it runs again"
    ))
}

/// `DIED_FILES_SHOWN`: the test files a death names per run.
pub const DIED_FILES_SHOWN: usize = 5;

/// `DEATH_CAUSE`.
pub const DEATH_CAUSE: &str = "A SIGKILL, or a test that signals its own process group (`kill(0, ...)`), ends a daemon this way.";

/// `testFileLabel(project, path)` (`src/core/run-log.ts`): `[project] path`, or the path.
pub fn test_file_label(file: &TestFileRef) -> JsString {
    if file.project.is_empty() {
        file.path.clone()
    } else {
        js!["[", file.project, "] ", file.path]
    }
}

fn died_files(refs: &[TestFileRef]) -> JsString {
    let shown: Vec<JsString> = refs
        .iter()
        .take(DIED_FILES_SHOWN)
        .map(test_file_label)
        .collect();
    let more = refs.len() - shown.len();
    let rest = if more > 0 {
        format!(" and {more} more")
    } else {
        String::new()
    };
    js![js::join(&shown, ", "), rest]
}

/// `deathText(died)`: `died without shutting down, during run <id> (revision N) of <files>`.
pub fn death_text(died: &Death) -> JsString {
    let during = if died.runs.is_empty() {
        JsString::from("between runs")
    } else {
        let runs: Vec<JsString> = died
            .runs
            .iter()
            .map(|r| {
                js![
                    "run ",
                    r.id,
                    " (revision ",
                    num(r.revision),
                    ") of ",
                    died_files(&r.test_files)
                ]
            })
            .collect();
        js!["during ", js::join(&runs, "; ")]
    };
    js!["died without shutting down, ", during]
}

/// `HANDOFF_BOUND_MS` (`src/core/presence/stored.ts`): `SUCCESSOR_LOCK_WAIT_MS` (120 s) and 10 s.
pub const HANDOFF_BOUND_MS: f64 = 130_000.0;

/// `shortText(short, command)`: the handoff that ended short, and what replaces its daemon.
pub fn short_text(short: &Short, command: &JsString) -> Result<JsString, InvalidTime> {
    let at = iso_string(short.since)?;
    Ok(js![
        "the handoff to ",
        short.claimed,
        " ended at ",
        at,
        " with a ",
        short.version,
        " daemon, which validates; no hook asks it to step down again, and `",
        command,
        " start` of ",
        short.claimed,
        " replaces it"
    ])
}

/// `stoppingState(stopping, age)`: `handing over from A to B since <time> (age), past its 130 s
/// bound`, each part when it applies.
pub fn stopping_state(stopping: &Stopping, age: Option<&str>) -> Result<JsString, InvalidTime> {
    let what = match &stopping.to {
        None => JsString::from("stopping"),
        Some(to) => js!["handing over from ", stopping.from, " to ", to],
    };
    let at = iso_string(stopping.since)?;
    let age = age.map_or(String::new(), |a| format!(" ({a})"));
    let past = if stopping.overdue {
        format!(
            ", past its {} s bound",
            num(js_round(HANDOFF_BOUND_MS / 1000.0))
        )
    } else {
        String::new()
    };
    Ok(js![what, " since ", at, age, past])
}

/// `stoppingNext(stopping, command)`: what it waits for, or that `start` finishes it.
pub fn stopping_next(stopping: &Stopping, command: &JsString) -> JsString {
    if stopping.overdue {
        return js!["`", command, " start` finishes it"];
    }
    match &stopping.to {
        None => "nothing validates until its lock frees".into(),
        Some(to) => js![to, " serves once the old daemon's lock frees"],
    }
}

/// `stoppingText(stopping, command, age)`: `stoppingState`, then `stoppingNext`.
pub fn stopping_text(
    stopping: &Stopping,
    command: &JsString,
    age: Option<&str>,
) -> Result<JsString, InvalidTime> {
    Ok(js![
        stopping_state(stopping, age)?,
        "; ",
        stopping_next(stopping, command)
    ])
}
