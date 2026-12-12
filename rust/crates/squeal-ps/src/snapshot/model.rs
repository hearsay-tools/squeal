//! `model.ts`'s `PsModel` and `FlagFindings`: what one window read, which the flags and the
//! shape take (spec 014 D11).

use squeal_json::JsString;

use crate::PsSource;
use crate::model::checkouts::PsFlag;
use crate::model::discover::Discovery;
use crate::model::held_commands::HeldCommandModel;
use crate::model::host::PoolReading;
use crate::model::measure::Sample;
use crate::model::pids::PidMap;
use crate::model::types::{Attribution, PsPlaces, PsUnknown};
use crate::model::work::DaemonWork;

/// `LocksRead`: how many of the window's two `/proc/locks` readings could be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LocksRead {
    Both,
    One,
    None,
}

/// `PsReading`: one sample with the work and attribution read at it.
pub struct PsReading {
    pub sample: Sample,
    pub work: PidMap<DaemonWork>,
    pub attribution: Attribution,
}

/// `PsModel`.
pub struct PsModel<'a> {
    pub now: f64,
    pub places: &'a PsPlaces,
    pub source: &'a dyn PsSource,
    pub locks_read: LocksRead,
    pub discovery: Discovery,
    pub first: PsReading,
    pub second: PsReading,
    pub pool: PoolReading,
    pub held_commands: Vec<HeldCommandModel>,
}

/// `PsOrphan`: a flagged process no live daemon owns.
#[derive(Debug, Clone, PartialEq)]
pub struct PsOrphan {
    pub pid: f64,
    pub comm: JsString,
    pub started_at: Option<f64>,
    pub flags: Vec<PsFlag>,
}

/// `PsFileFlag`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsFileFlag {
    pub flag: &'static str,
    pub reason: String,
    pub path: String,
    pub count: f64,
    pub bytes: f64,
    pub command: JsString,
}

/// `PsUnflaggedFiles`.
#[derive(Debug, Clone, PartialEq)]
pub struct PsUnflaggedFiles {
    pub kind: &'static str,
    pub count: f64,
}

/// `FlagFindings`.
#[derive(Debug, Clone, Default)]
pub struct FlagFindings {
    pub daemons: PidMap<Vec<PsFlag>>,
    pub states: PidMap<String>,
    pub drain_left_ms: PidMap<f64>,
    pub processes: PidMap<Vec<PsFlag>>,
    pub orphans: Vec<PsOrphan>,
    pub files: Vec<PsFileFlag>,
    pub unflagged: Vec<PsUnflaggedFiles>,
    pub unknown: Vec<PsUnknown>,
}

/// A flag with its reason and command as text.
pub fn flag_of(flag: &'static str, reason: impl Into<JsString>, command: Option<String>) -> PsFlag {
    PsFlag {
        flag,
        reason: reason.into(),
        command: command.map(JsString::from),
    }
}
