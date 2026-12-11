//! A lane's line: the slow tier's (`src/core/state/slow.ts`) and a configured group's
//! (`src/core/state/groups.ts`), with the reads one header shares (`lane-reads.ts`).

use std::cell::OnceCell;
use std::collections::{HashMap, HashSet};

use squeal_json::{Object, Value};
use squeal_store::repos::{self, DaemonRecord, WorktreeRecord};
use squeal_store::{Snapshot, StoreError};

use crate::input::{Probes, SlowFacts};
use crate::model::{KeyRow, Phase, TestFileRef, Validity};
use crate::reads::{meta_json, meta_key};
use crate::states::{WorktreeStates, class_of};

pub const SLOW_GROUP: &str = "slow";
pub const TESTS_GROUP: &str = "tests";

/// A lane file's class on its line (`SlowClass`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LaneClass {
    Current,
    Pending,
    NotRun,
}

/// A lane's counts without its activity (`LaneCounts`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneCounts {
    pub test_files: i64,
    pub current: i64,
    pub pending: i64,
    pub not_run: i64,
    pub current_at: Option<i64>,
    pub current_up_to: Option<i64>,
}

impl LaneCounts {
    pub fn into_object(&self, o: &mut Object) {
        o.insert("testFiles", self.test_files);
        o.insert("current", self.current);
        o.insert("pending", self.pending);
        o.insert("notRun", self.not_run);
        o.insert("currentAt", self.current_at);
        if let Some(up) = self.current_up_to {
            o.insert("currentUpTo", up);
        }
    }
}

/// `classifySlowFilesOf`: each listed file of the lane, by class.
pub fn classify_slow(
    states: &WorktreeStates,
    keys: &[KeyRow],
    in_lane: &dyn Fn(&TestFileRef) -> bool,
) -> Vec<(String, LaneClass)> {
    let mut files: Vec<(String, LaneClass)> = Vec::new();
    for row in keys {
        if !in_lane(&row.test_file) {
            continue;
        }
        let id = row.test_file.id();
        let own = states.file(&id).map(|f| &f.all);
        let class = match own {
            None => none_class(row),
            Some(own) if own.count == 0 => none_class(row),
            Some(own) if own.has(Validity::Pending) => LaneClass::Pending,
            Some(own) if own.validity[Validity::Current.index()] == own.count => LaneClass::Current,
            Some(_) => LaneClass::NotRun,
        };
        set(&mut files, id, class);
    }
    files
}

fn none_class(row: &KeyRow) -> LaneClass {
    if row.key.is_some() && row.pending.is_some() {
        LaneClass::Pending
    } else {
        LaneClass::NotRun
    }
}

/// `classifyGroupFilesOf`: a configured group's files by `classOf`.
pub fn classify_group(
    states: &WorktreeStates,
    keys: &[KeyRow],
    in_lane: &dyn Fn(&TestFileRef) -> bool,
) -> Vec<(String, LaneClass)> {
    let mut files = Vec::new();
    for row in keys {
        if !in_lane(&row.test_file) {
            continue;
        }
        let id = row.test_file.id();
        let class = match class_of(Some(row), states.file(&id).map(|f| &f.all)) {
            Validity::Current => LaneClass::Current,
            Validity::Pending => LaneClass::Pending,
            _ => LaneClass::NotRun,
        };
        set(&mut files, id, class);
    }
    files
}

/// A `Map.set`: a key seen again keeps its place and takes the new value.
fn set(files: &mut Vec<(String, LaneClass)>, id: String, class: LaneClass) {
    match files.iter_mut().find(|(seen, _)| *seen == id) {
        Some(entry) => entry.1 = class,
        None => files.push((id, class)),
    }
}

/// `laneCounts`: the lane's files by class and the revisions the current ones ran at.
pub fn lane_counts(states: &WorktreeStates, files: &[(String, LaneClass)]) -> LaneCounts {
    let mut counts = LaneCounts {
        test_files: files.len() as i64,
        current: 0,
        pending: 0,
        not_run: 0,
        current_at: None,
        current_up_to: None,
    };
    let mut up_to: Option<i64> = None;
    for (id, class) in files {
        match class {
            LaneClass::Current => counts.current += 1,
            LaneClass::Pending => counts.pending += 1,
            LaneClass::NotRun => counts.not_run += 1,
        }
        if *class != LaneClass::Current {
            continue;
        }
        let Some(own) = states.file(id) else { continue };
        let (Some(at), Some(to)) = (own.current_at, own.current_up_to) else {
            continue;
        };
        counts.current_at = Some(counts.current_at.map_or(at, |c| c.min(at)));
        up_to = Some(up_to.map_or(to, |u| u.max(to)));
    }
    counts.current_up_to = up_to.filter(|&u| Some(u) != counts.current_at);
    counts
}

/// The lanes' requests the live daemon published (`LaneRequests`).
#[derive(Debug, Clone, Default)]
pub struct LaneRequests {
    pub narrow: HashMap<String, String>,
    pub commit: HashMap<String, String>,
    pub requested: HashSet<String>,
}

/// What one header read reads of the worktree row and its lanes, each once (`LaneReads`).
pub struct LaneReads<'s, 'c> {
    s: &'s Snapshot<'c>,
    worktree_id: String,
    worktree: OnceCell<Option<WorktreeRecord>>,
    requests: OnceCell<LaneRequests>,
    slow_activity: OnceCell<Option<Value>>,
    group_activities: OnceCell<Option<squeal_json::Object>>,
    in_turn: OnceCell<bool>,
}

impl<'s, 'c> LaneReads<'s, 'c> {
    pub fn new(s: &'s Snapshot<'c>, worktree_id: &str) -> Self {
        Self {
            s,
            worktree_id: worktree_id.to_owned(),
            worktree: OnceCell::new(),
            requests: OnceCell::new(),
            slow_activity: OnceCell::new(),
            group_activities: OnceCell::new(),
            in_turn: OnceCell::new(),
        }
    }

    pub fn worktree(&self) -> Result<Option<&WorktreeRecord>, StoreError> {
        if self.worktree.get().is_none() {
            let row = repos::worktree(self.s, &self.worktree_id)?;
            let _ = self.worktree.set(row);
        }
        Ok(self.worktree.get().and_then(Option::as_ref))
    }

    pub fn daemon(&self) -> Result<Option<&DaemonRecord>, StoreError> {
        Ok(self.worktree()?.and_then(|w| w.daemon.as_ref()))
    }

    /// `publishedLaneRequests` of the live daemon; none without one.
    pub fn requests(&self) -> Result<&LaneRequests, StoreError> {
        if self.requests.get().is_none() {
            let started = self.daemon()?.map(|d| d.started_at);
            let requests = match started {
                None => LaneRequests::default(),
                Some(started) => published_requests(self.s, &self.worktree_id, started)?,
            };
            let _ = self.requests.set(requests);
        }
        Ok(self.requests.get().expect("set above"))
    }

    /// `group`'s published activity (`readGroupActivity`), as `toSlowActivity` reads it.
    pub fn activity(&self, group: &str) -> Result<Option<Value>, StoreError> {
        if group == SLOW_GROUP {
            if self.slow_activity.get().is_none() {
                let raw = meta_json(self.s, &meta_key("slow-tier:", &self.worktree_id))?;
                let _ = self
                    .slow_activity
                    .set(raw.and_then(|v| to_slow_activity(&v)));
            }
            return Ok(self.slow_activity.get().cloned().flatten());
        }
        if self.group_activities.get().is_none() {
            let raw = meta_json(self.s, &meta_key("group-tier:", &self.worktree_id))?;
            let entries = match raw {
                Some(Value::Object(entries)) => Some(entries),
                _ => None,
            };
            let _ = self.group_activities.set(entries);
        }
        let entry = self
            .group_activities
            .get()
            .and_then(Option::as_ref)
            .and_then(|entries| entries.get(group));
        Ok(entry.and_then(to_slow_activity))
    }

    /// Whether a registered consumer of the worktree is in a turn (`consumerInTurn`).
    pub fn in_turn(&self) -> Result<bool, StoreError> {
        if let Some(&known) = self.in_turn.get() {
            return Ok(known);
        }
        let turns = meta_json(self.s, &meta_key("turn:", &self.worktree_id))?;
        let turns = match turns {
            Some(Value::Object(turns)) => turns,
            _ => squeal_json::Object::new(),
        };
        let consumers = repos::consumers(self.s, &self.worktree_id)?;
        let in_turn = consumers.iter().any(|record| {
            let turn = turns.get(&repos::slot(&record.consumer));
            matches!(turn, Some(Value::Object(t)) if t.get("turn").is_some_and(|v| *v == "in-turn"))
        });
        let _ = self.in_turn.set(in_turn);
        Ok(in_turn)
    }
}

/// `publishedLaneRequests`: the narrow and commit asks and the requested groups, as of a moment
/// no earlier than the live daemon's start.
fn published_requests(
    s: &Snapshot<'_>,
    worktree_id: &str,
    daemon_started_at: i64,
) -> Result<LaneRequests, StoreError> {
    let Some(row) = meta_json(s, &meta_key("narrow-asks:", worktree_id))? else {
        return Ok(LaneRequests::default());
    };
    let at = match row.get("at") {
        Some(Value::Int(n)) => *n as f64,
        Some(Value::Real(x)) => *x,
        _ => return Ok(LaneRequests::default()),
    };
    if at < daemon_started_at as f64 || row.get("asks").and_then(Value::as_array).is_none() {
        return Ok(LaneRequests::default());
    }
    let entries = |value: Option<&Value>| -> HashMap<String, String> {
        let mut out = HashMap::new();
        for entry in value.and_then(Value::as_array).into_iter().flatten() {
            let Some(pair) = entry.as_array() else {
                continue;
            };
            let (Some(id), Some(key)) = (
                pair.first().and_then(Value::as_str),
                pair.get(1).and_then(Value::as_str),
            ) else {
                continue;
            };
            out.insert(id.to_owned(), key.to_owned());
        }
        out
    };
    let requested = row
        .get("requested")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|name| name.as_str().map(str::to_owned))
        .collect();
    Ok(LaneRequests {
        narrow: entries(row.get("asks")),
        commit: entries(row.get("commit")),
        requested,
    })
}

const WAITS: [&str; 5] = ["fast", "idle", "slot", "pool", "load"];
const SLOT_WAITS: [&str; 4] = ["held", "turn", "in use", "free"];

/// `toSlowActivity`: a published activity, normalized; `None` for none or one not read as one.
pub fn to_slow_activity(value: &Value) -> Option<Value> {
    let Value::Object(v) = value else { return None };
    let kind = v.get("kind").and_then(Value::as_str);
    let wait = v.get("for").and_then(Value::as_str);
    if kind == Some("waiting") && wait.is_some_and(|w| WAITS.contains(&w)) {
        let wait = wait.expect("checked");
        let slot = v
            .get("slot")
            .and_then(Value::as_str)
            .filter(|s| wait == "slot" && SLOT_WAITS.contains(s));
        let at = slot.and_then(|_| slot_at(v.get("slotAt")?));
        let mut o = Object::new();
        o.insert("kind", "waiting");
        o.insert("for", wait);
        if let Some(slot) = slot {
            o.insert("slot", slot);
        }
        if let Some(at) = at {
            o.insert("slotAt", at);
        }
        return Some(Value::Object(o));
    }
    let path = v.get("path").and_then(Value::as_str);
    let since = v
        .get("since")
        .filter(|s| matches!(s, Value::Int(_) | Value::Real(_)));
    if kind == Some("running")
        && let (Some(path), Some(since)) = (path, since)
    {
        let last = v
            .get("lastDurationMs")
            .filter(|s| matches!(s, Value::Int(_) | Value::Real(_)))
            .cloned()
            .unwrap_or(Value::Null);
        let paths = v.get("paths").and_then(Value::as_array);
        let several = paths.filter(|p| p.len() > 1 && p.iter().all(|x| x.as_str().is_some()));
        let mut o = Object::new();
        o.insert("kind", "running");
        o.insert("path", path);
        if let Some(paths) = several {
            o.insert("paths", Value::Array(paths.clone()));
        }
        o.insert("since", since.clone());
        o.insert("lastDurationMs", last);
        return Some(Value::Object(o));
    }
    None
}

/// `slotAtOf`: `{ dir, permits }` with at least one permit.
fn slot_at(value: &Value) -> Option<Value> {
    let dir = value.get("dir")?.as_js_str()?;
    let permits = match value.get("permits")? {
        Value::Int(n) if *n >= 1 => Value::Int(*n),
        Value::Real(x) if *x >= 1.0 => Value::Real(*x),
        _ => return None,
    };
    Some(squeal_json::object! { "dir" => dir, "permits" => permits })
}

/// `liveActivity`: the published activity of `group`'s lane, as true now.
pub fn live_activity(
    reads: &LaneReads<'_, '_>,
    keys: &[KeyRow],
    in_lane: &dyn Fn(&TestFileRef) -> bool,
    group: &str,
    probes: &dyn Probes,
) -> Result<Option<Value>, StoreError> {
    let Some(activity) = reads.activity(group)? else {
        return Ok(None);
    };
    if activity["kind"] == "waiting" {
        if activity["for"] == "slot" {
            return Ok(Some(slot_now(&activity, group, probes)));
        }
        if activity["for"] != "idle" || reads.in_turn()? {
            return Ok(Some(activity));
        }
        let fast = keys
            .iter()
            .any(|row| row.pending.is_some() && !in_lane(&row.test_file));
        return Ok(fast.then(|| squeal_json::object! { "kind" => "waiting", "for" => "fast" }));
    }
    let since = activity["since"].clone();
    if let Some(daemon) = reads.daemon()?
        && number_of(&since) < daemon.started_at as f64
    {
        return Ok(None);
    }
    let running: HashSet<&str> = keys
        .iter()
        .filter(|row| row.pending == Some(Phase::Running) && in_lane(&row.test_file))
        .map(|row| row.test_file.path.as_str())
        .collect();
    let named: Vec<Value> = match activity.get("paths").and_then(Value::as_array) {
        Some(paths) => paths.clone(),
        None => vec![activity["path"].clone()],
    };
    let still: Vec<&str> = named
        .iter()
        .filter_map(Value::as_str)
        .filter(|p| running.contains(p))
        .collect();
    let Some((&path, rest)) = still.split_first() else {
        return Ok(None);
    };
    let mut o = Object::new();
    o.insert("kind", "running");
    o.insert("path", path);
    if !rest.is_empty() {
        o.insert(
            "paths",
            Value::Array(still.iter().map(|p| Value::from(*p)).collect()),
        );
    }
    o.insert("since", since);
    o.insert("lastDurationMs", activity["lastDurationMs"].clone());
    Ok(Some(Value::Object(o)))
}

fn number_of(value: &Value) -> f64 {
    match value {
        Value::Int(n) => *n as f64,
        Value::Real(x) => *x,
        _ => f64::NAN,
    }
}

/// `slotNow`: a slot wait as its slot's permits read now, without `slotAt`.
fn slot_now(activity: &Value, group: &str, probes: &dyn Probes) -> Value {
    let Value::Object(all) = activity else {
        return activity.clone();
    };
    let mut shown = Object::new();
    for (key, value) in all.iter() {
        if key.as_str() != Some("slotAt") {
            shown.insert(key.clone(), value.clone());
        }
    }
    let published = all.get("slot").and_then(Value::as_str);
    let at = all.get("slotAt");
    let (Some(at), Some(published @ ("held" | "turn"))) = (at, published) else {
        return Value::Object(shown);
    };
    let permits = number_of(&at["permits"]);
    // The permits' directory as Node's file system reads it: UTF-8, a lone surrogate as U+FFFD.
    let dir = at["dir"]
        .as_js_str()
        .map(|d| d.to_string_lossy())
        .unwrap_or_default();
    let now = match probes.held_permits(&dir, permits, group) {
        None => published,
        Some(held) if (held.len() as f64) < permits => {
            if published == "held" {
                "free"
            } else {
                "turn"
            }
        }
        Some(held) => {
            let proved = held.iter().filter(|p| !p.unknown).count() as f64;
            if proved >= permits {
                "in use"
            } else {
                published
            }
        }
    };
    shown.insert("slot", now);
    Value::Object(shown)
}

/// `slowTierOf`: the lane's state with the policy's Stop wait and moment.
pub fn slow_tier(lane: &LaneCounts, activity: Option<Value>, view: &SlowFacts) -> Value {
    let mut o = Object::new();
    lane.into_object(&mut o);
    o.insert("activity", activity);
    if let Some(wait) = view.stop_wait_ms {
        o.insert("stopWaitMs", wait);
        if view.max_holds != 1.0 {
            o.insert("maxHolds", view.max_holds);
        }
    }
    if view.pauses_only {
        o.insert("pausesOnly", true);
    }
    Value::Object(o)
}
