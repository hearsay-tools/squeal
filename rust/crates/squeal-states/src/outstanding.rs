//! `outstanding` (`outstandingOf`, `src/core/status/outstanding.ts`): the work that keeps the
//! worktree's test files from being current, as groups of files that read alike, each with where
//! they stand, in the order status prints them.

use std::collections::HashMap;

use squeal_code::Collation;
use squeal_json::{JsString, Object, Value};
use squeal_store::{Snapshot, StoreError};

use crate::input::{DaemonView, Group, PolicyView, SlowFacts};
use crate::js::kind;
use crate::lanes::{SLOW_GROUP, TESTS_GROUP};
use crate::model::TestFileRef;
use crate::standing::{Reads, Standings, unlisted};
use crate::standing_groups::{group_id, widest};
use crate::waits::{QueueReads, group_lanes, retry_wait_of};

/// What `outstandingOf` reads beyond `standingsOf`'s rows (`OutstandingReads`).
pub struct OutstandingReads<'a> {
    pub reads: &'a Reads<'a>,
    pub daemon: &'a DaemonView,
    /// The `pendingRetries` value.
    pub pending_retries: Option<&'a Value>,
    /// The `checkpoint` value.
    pub checkpoint: Option<&'a Value>,
}

/// Groups in the order status prints them (`ORDER`).
const ORDER: [&str; 18] = [
    "no-daemon",
    "listing",
    "unlisted",
    "on-hold",
    "remote-unbound",
    "checkpoint",
    "retry",
    "no-install",
    "setup-failed",
    "runner",
    "timed-out",
    "no-result",
    "stale",
    "never-run",
    "claim",
    "running",
    "queued",
    "slow",
];

fn group(standing: Object, files: Vec<Value>) -> Value {
    squeal_json::object! { "standing" => standing, "files" => files }
}

/// `outstandingOf(store, worktreeId, root, reads, now, load)`.
pub fn outstanding_of(
    s: &Snapshot<'_>,
    o: &OutstandingReads<'_>,
    collation: &Collation,
) -> Result<Value, StoreError> {
    let r = o.reads;
    let header = r.header;
    let daemon = &o.daemon.0;
    // Row 011-34: a stopping daemon validates nothing; its group's text says it stops.
    let stopping = daemon.get("stopping");
    if !o.daemon.alive() || stopping.is_some() {
        // `daemon.stopping?.since ?? (alive ? null : daemon.since)`; `undefined` is left out.
        let since = match stopping
            .and_then(|st| st.get("since"))
            .filter(|v| !v.is_null())
        {
            Some(since) => Some(since.clone()),
            None if o.daemon.alive() => Some(Value::Null),
            None => daemon.get("since").cloned(),
        };
        let mut standing = Object::new();
        standing.insert("kind", "no-daemon");
        if let Some(since) = since {
            standing.insert("since", since);
        }
        standing.insert(
            "revision",
            header.get("revision").cloned().unwrap_or(Value::Null),
        );
        return Ok(Value::Array(vec![group(standing, Vec::new())]));
    }
    if header.get("testFilesListed") == Some(&Value::Bool(false)) {
        let standing = squeal_json::object! { "kind" => "listing" };
        let Value::Object(standing) = standing else {
            unreachable!("an object")
        };
        return Ok(Value::Array(vec![group(standing, Vec::new())]));
    }
    let retries = retry_standings(o);
    let mut refs: Vec<&TestFileRef> = r.keys.iter().map(|row| &row.test_file).collect();
    refs.sort_by(|a, b| collation.compare(&a.id(), &b.id()));
    let standings = Standings::new(s, r)?;
    let mut groups = Groups::default();
    for file in refs {
        if let Some(retry) = retries.get(&file.id()) {
            groups.add(retry.clone(), Some(file));
            continue;
        }
        let Some(standing) = standings.standing(file)? else {
            continue;
        };
        let held = kind(&standing) == "running" && standing.get("setup").is_some();
        if r.policy.group_of(file) != TESTS_GROUP && !held {
            continue;
        }
        groups.add(standing, Some(file));
    }
    // The revision's own line, unless a group of its queued files already says it (row 011-57).
    let said = groups.list.iter().any(|(g, _)| kind(g) == "unlisted");
    if header.get("runnerPartPending") == Some(&Value::Bool(true)) && !said {
        groups.add(unlisted(header, r.policy), None);
    }
    let owed = o.checkpoint.and_then(|c| c.get("owed"));
    if o.checkpoint.is_some() && !owed.is_some_and(truthy) {
        let mut checkpoint = Object::new();
        checkpoint.insert("kind", "checkpoint");
        groups.add(checkpoint, None);
    }
    let order = |g: &(Object, Vec<Value>)| {
        ORDER
            .iter()
            .position(|k| *k == kind(&g.0))
            .map_or(-1, |i| i as i64)
    };
    groups.list.sort_by_key(order);
    let listed = groups.list.into_iter().map(|(s, files)| group(s, files));
    Ok(Value::Array(listed.collect()))
}

/// The groups by id, in first-added order (`groups`, a `Map`).
#[derive(Default)]
struct Groups {
    list: Vec<(Object, Vec<Value>)>,
    at: HashMap<JsString, usize>,
}

impl Groups {
    /// `add(standing, ref)`: a file joins the group its standing reads in, which keeps the
    /// widest standing.
    fn add(&mut self, standing: Object, file: Option<&TestFileRef>) {
        let mut id = group_id(&standing);
        id.push_str(&waits_id(&standing));
        let file = file.map(TestFileRef::json);
        match self.at.get(&id) {
            None => {
                self.at.insert(id, self.list.len());
                self.list.push((standing, file.into_iter().collect()));
            }
            Some(&i) => {
                let (kept, files) = &mut self.list[i];
                files.extend(file);
                *kept = widest(std::mem::take(kept), standing);
            }
        }
    }
}

/// JavaScript's truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Int(n) => *n != 0,
        Value::Real(x) => *x != 0.0 && !x.is_nan(),
        Value::String(s) => !s.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// `waitsId`: retries held by different things, or since different times, read apart.
fn waits_id(standing: &Object) -> String {
    match standing.get("waits") {
        Some(waits) if kind(standing) == "retry" => format!(" {}", squeal_json::to_string(waits)),
        _ => String::new(),
    }
}

/// `retryStandings`: each pending retry's standing, by `testFileId`.
fn retry_standings(o: &OutstandingReads<'_>) -> HashMap<String, Object> {
    let r = o.reads;
    let policy = r.policy;
    let lanes = group_lanes(r.header.get("groupTiers"));
    let is_slow = |f: &TestFileRef| policy.group_of(f) != TESTS_GROUP;
    let group_of = |f: &TestFileRef| lanes.get(policy.group_of(f)).copied();
    let activity = r
        .header
        .get("slowTier")
        .and_then(|tier| tier.get("activity"))
        .filter(|a| !a.is_null());
    let queue = QueueReads {
        is_slow: &is_slow,
        activity,
        runs: r.runs,
        group_of: &group_of,
    };
    let mut retries = HashMap::new();
    let listed = o
        .pending_retries
        .and_then(|p| p.get("retries"))
        .and_then(Value::as_array);
    for entry in listed.into_iter().flatten() {
        let Some(file) = TestFileRef::from_json(&entry["testFile"]) else {
            continue;
        };
        let running_since = entry.get("runningSince").cloned().unwrap_or(Value::Null);
        let claimed = &entry["claimedBy"];
        let queued = *claimed == r.wt && running_since.is_null();
        let mut standing = Object::new();
        standing.insert("kind", "retry");
        standing.insert("reason", entry["reason"].clone());
        standing.insert("noResult", entry["noResult"] == Value::Bool(true));
        standing.insert("runningSince", running_since);
        standing.insert("elsewhere", !claimed.is_null() && *claimed != r.wt);
        if queued {
            standing.insert("waits", retry_wait_of(&file, &queue));
        }
        retries.insert(file.id(), standing);
    }
    retries
}

/// The policy of a root the inputs hold none of: `readPolicy` of a root with no
/// `squeal.config.json`, its defaults.
pub struct NoPolicy {
    groups: Vec<Group>,
}

impl Default for NoPolicy {
    fn default() -> Self {
        let group = |name: &str, after: Vec<String>, quiet_ms: f64| Group {
            name: name.to_owned(),
            index: None,
            at: "edit".to_owned(),
            after,
            quiet_ms,
            select: "marked".to_owned(),
            stop_requires: false,
        };
        Self {
            groups: vec![
                group(TESTS_GROUP, Vec::new(), 0.0),
                group(SLOW_GROUP, vec![TESTS_GROUP.to_owned()], 3_000.0),
            ],
        }
    }
}

impl PolicyView for NoPolicy {
    fn checks(&self) -> bool {
        false
    }
    fn slow(&self) -> Option<&SlowFacts> {
        None
    }
    fn groups(&self) -> &[Group] {
        &self.groups
    }
    fn group_of(&self, _: &TestFileRef) -> &str {
        TESTS_GROUP
    }
    fn is_slow(&self, _: &TestFileRef) -> bool {
        false
    }
    fn stop_wait_bound_ms(&self) -> f64 {
        120_000.0
    }
    fn slow_max_parallel(&self) -> f64 {
        4.0
    }
    fn listing_runners(&self) -> &[String] {
        &[]
    }
    fn baseline_on_start(&self) -> &str {
        "lookup-only"
    }
    fn runner_timeout_ms(&self) -> Option<f64> {
        Some(600_000.0)
    }
    fn slow_trigger(&self) -> &str {
        "continuous"
    }
    fn runner_kind(&self, _: &str) -> &str {
        "vitest"
    }
}
