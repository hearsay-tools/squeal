//! The status header (`headerWith`, `src/core/state/header.ts`) and its part made from the states,
//! keys and policy alone (`headerPartOf`, `header-part.ts`).

use std::collections::HashSet;

use squeal_code::Collation;
use squeal_json::{Object, Value};
use squeal_store::{
    Snapshot, StoreError,
    failed_runners::{FailedRunner, FailedRunners},
};

use crate::commit::commit_line;
use crate::input::{Inputs, PolicyView};
use crate::lanes::{
    LaneCounts, LaneReads, TESTS_GROUP, classify_group, classify_slow, lane_counts, live_activity,
    slow_tier,
};
use crate::model::{KeyRow, Kind, Origin, Phase, TestFileRef, Validity, by_phase, validity_counts};
use crate::queue::QUEUE_UNKNOWN;
use crate::reads::{
    checkpoint_by_id, last_at_other_head, last_completed, last_completed_full, meta_json, meta_key,
};
use crate::remote::dormant_field;
use crate::states::{WorktreeStates, class_of, phases_of};

/// The header, as `headerWith` returns it, and what the sections after it read of it.
pub struct Header {
    pub json: Object,
    pub revision: i64,
    /// The commit's head, when there is a commit (`header.commit.head`).
    pub head: Option<String>,
    /// The on-request files it counted (`onRequestFiles`), by `testFileId`.
    pub on_request: HashSet<String>,
}

impl Header {
    pub fn get(&self, key: &str) -> Option<&Value> {
        self.json.get(key)
    }
}

/// `headerWith(store, worktreeId, keys, (policy, asked) => headerPartOf(states, keys, policy,
/// undefined, held, asked))`, as `snapshot()` calls it.
pub fn read_header(
    s: &Snapshot<'_>,
    inputs: &Inputs<'_>,
    states: &WorktreeStates,
    keys: &[KeyRow],
    held: &HashSet<String>,
    collation: &Collation,
) -> Result<Header, StoreError> {
    let wt = inputs.worktree_id;
    let reads = LaneReads::new(s, wt, inputs.worktree);
    let latest = inputs.latest;
    let revision = latest.map_or(0, |r| r.number);
    let commit = revision_commit(s, wt, latest)?;
    let refined = read_refined(s, wt)?;
    let wait = install_wait(s, wt)?;
    let awaiting = wait.is_some();
    let last = last_completed_full(s, wt)?;
    let failed = FailedRunners::read(s, wt)?;
    let lane = if awaiting {
        None
    } else {
        let latest_done = last_completed(s, wt)?;
        match latest_done {
            Some(done) if done.lane.is_some() && last.as_ref().is_none_or(|l| l.id != done.id) => {
                Some(squeal_json::object! {
                    "lane" => done.lane.clone().expect("checked"),
                    "revision" => done.revision,
                })
            }
            _ => None,
        }
    };
    let policy = inputs.worktree.and_then(|w| (inputs.policy)(&w.root));
    let policy = policy.as_deref();
    let on_request = on_request_files(s, wt, keys, policy, &reads)?;
    let queue_known = inputs.queue.known(revision);
    let part = HeaderPart::of(states, keys, policy, held, &on_request, collation);
    let optimizer_off = s
        .meta(&meta_key("optimizer-off.", wt))?
        .filter(|text| !text.is_empty());
    let runner_part_pending = refined.is_some_and(|r| js_revision(revision) > r);
    let listed = part.listed || (!awaiting && last.is_some());

    let mut o = Object::new();
    o.insert("revision", revision);
    if let Some(commit) = &commit {
        o.insert("commit", commit.clone());
    }
    o.insert("counts", validity_counts(&part.counts));
    o.insert("fileLevelCounts", validity_counts(&part.file_level_counts));
    o.insert(
        "testFilesWithoutChecks",
        squeal_json::object! {
            "pending" => part.without_checks.0,
            "unknown" => part.without_checks.1,
        },
    );
    for (key, value) in part.not_current.iter() {
        o.insert(key.clone(), value.clone());
    }
    let mut full = Object::new();
    full.insert(
        "atCurrentRevision",
        // No checkpoint covers the files of a runner that cannot list (003-52).
        !awaiting && failed.is_empty() && last.as_ref().is_some_and(|l| l.revision == revision),
    );
    full.insert("lastCompletedRevision", last.as_ref().map(|l| l.revision));
    if let Some(lane) = lane {
        full.insert("lane", lane);
    }
    o.insert("fullSuite", Value::Object(full));
    if !failed.is_empty() {
        let runners = failed.runners.iter().map(FailedRunner::json).collect();
        o.insert("failedRunners", Value::Array(runners));
    }
    o.insert("testFilesListed", listed);
    for (key, value) in dormant_field(s, wt)?.iter() {
        o.insert(key.clone(), value.clone());
    }
    o.insert("inheritedCount", part.inherited_count);
    o.insert("inheritedFileLevelCount", part.inherited_file_level_count);
    if part.imported_count != 0 {
        o.insert("importedCount", part.imported_count);
    }
    o.insert("refinedRevision", refined);
    o.insert("runnerPartPending", runner_part_pending);
    if runner_part_pending && let Some(policy) = policy {
        let runners: Vec<Value> = policy.listing_runners().iter().map(Value::from).collect();
        o.insert("listingRunners", Value::Array(runners));
    }
    if let Some(pending) = &part.slow_pending {
        o.insert("slowPending", pending.clone());
    }
    if let (Some(policy), Some(lane)) = (policy, &part.slow_lane)
        && let Some(view) = policy.slow()
    {
        let in_lane = |f: &TestFileRef| policy.is_slow(f);
        let activity = live_activity(&reads, keys, &in_lane, "slow", inputs.probes)?;
        let mut tier = slow_tier(lane, activity, view);
        if !queue_known && lane.not_run > 0 {
            tier.insert(QUEUE_UNKNOWN, true);
        }
        o.insert("slowTier", Value::Object(tier));
    }
    if let (Some(policy), Some(groups)) = (policy, &part.groups) {
        let line = commit_line(s, wt)?;
        let tiers = group_tiers(&reads, keys, policy, &groups.lanes, inputs, queue_known)?;
        o.insert("groupTiers", tiers);
        o.insert("lanePending", groups.lane_pending.clone());
        if !groups.tests_at_edit {
            o.insert("noTestsAtEdit", true);
        }
        if let Some(line) = line {
            o.insert("commitLine", line);
        }
    }
    if let Some(wait) = wait {
        o.insert("awaitingInstall", true);
        if !wait.0.is_empty() {
            o.insert(
                "missingInstalls",
                Value::Array(wait.0.into_iter().map(Value::from).collect()),
            );
        }
        if let Some(command) = wait.1 {
            o.insert("installCommand", command);
        }
    }
    if let Some(text) = optimizer_off {
        o.insert("optimizerOff", text);
    }
    let head = commit
        .as_ref()
        .and_then(|c| c["head"].as_str().map(str::to_owned));
    Ok(Header {
        json: o,
        revision,
        head,
        on_request,
    })
}

/// `readRevisionCommit`: the commit beside the latest revision; `None` while nothing is recorded
/// and before a first commit. Public for `squeal-status`'s no-daemon notice (`staleness` in
/// `src/cli/status-stale.ts`), which `squeal status` and `squeal code` print (row 032-22, agreed
/// with the coordinator 2026-12-12).
pub fn revision_commit(
    s: &Snapshot<'_>,
    wt: &str,
    latest: Option<&squeal_store::repos::Revision>,
) -> Result<Option<Value>, StoreError> {
    let moved = head_move(s, wt)?;
    let number = latest.map_or(0, |r| r.number);
    let latest_head = latest.and_then(|r| r.head.clone());
    if let Some((head, dirty, at)) = &moved
        && *at >= number
        && (latest.is_none() || *head != latest_head)
    {
        return Ok(head.as_ref().map(|head| commit(head, 0, *dirty)));
    }
    let (Some(latest), Some(head)) = (latest, latest_head) else {
        return Ok(None);
    };
    let current = moved.as_ref().is_some_and(|m| m.2 >= number);
    let other = last_at_other_head(s, wt, &head)?;
    let since = match &moved {
        Some((Some(moved_head), _, at)) if *moved_head == head && *at >= other.unwrap_or(0) => *at,
        _ => other.map_or(0, |o| o + 1),
    };
    let dirty = if current {
        moved.as_ref().expect("current").1
    } else {
        latest.dirty
    };
    Ok(Some(commit(&head, (number - since).max(0), dirty)))
}

fn commit(head: &str, since_head: i64, dirty: bool) -> Value {
    squeal_json::object! { "head" => head, "sinceHead" => since_head, "dirty" => dirty }
}

/// `readHeadMove`: `(head, dirty, revision)`; `None` when there is none or it is not one.
fn head_move(
    s: &Snapshot<'_>,
    wt: &str,
) -> Result<Option<(Option<String>, bool, i64)>, StoreError> {
    let Some(value) = meta_json(s, &meta_key("head-move.", wt))? else {
        return Ok(None);
    };
    let head = match value.get("head") {
        Some(Value::Null) => None,
        Some(Value::String(text)) => Some(text.to_string_lossy().into_owned()),
        _ => return Ok(None),
    };
    let (Some(dirty), Some(revision)) = (
        value.get("dirty").and_then(Value::as_bool),
        value.get("revision").and_then(crate::model::number),
    ) else {
        return Ok(None);
    };
    Ok(Some((head, dirty, revision)))
}

/// `readRefined`: the refined revision; `None` when none is recorded or it is not a whole number
/// (`Number.isInteger`). It stays the JavaScript number: stored text may hold one past 64 bits
/// (`1e20`), which a cast to `i64` saturated (review wave-3b N1).
fn read_refined(s: &Snapshot<'_>, wt: &str) -> Result<Option<f64>, StoreError> {
    let raw = s.meta(&meta_key("refined.", wt))?;
    Ok(raw
        .and_then(|raw| js_number(&raw))
        .filter(|x| x.is_finite() && x.fract() == 0.0))
}

/// A revision as JavaScript compares it with the refined one: a number.
#[allow(clippy::cast_precision_loss)] // Revisions are SQLite integers far below 2^53.
pub(crate) fn js_revision(revision: i64) -> f64 {
    revision as f64
}

/// The header's `refinedRevision`, the number `readRefined` gave; `None` for `null`.
pub(crate) fn refined_of(header: &squeal_json::Object) -> Option<f64> {
    match header.get("refinedRevision")? {
        Value::Real(x) => Some(*x),
        Value::Int(n) => Some(js_revision(*n)),
        _ => None,
    }
}

/// `Number(text)` (`squeal_keys::js_number`, the workspace's one converter, review wave-3 N1);
/// `None` for `NaN`.
pub(crate) fn js_number(text: &str) -> Option<f64> {
    let n = squeal_keys::js_number::string_to_number(text);
    (!n.is_nan()).then_some(n)
}

/// The workspaces an install wait still misses, and its command.
type InstallWait = (Vec<String>, Option<String>);

/// `readInstallWait`: the workspaces still missing and the command; `None` when none is awaited.
fn install_wait(s: &Snapshot<'_>, wt: &str) -> Result<Option<InstallWait>, StoreError> {
    let raw = s.meta(&meta_key("awaiting-install.", wt))?;
    let workspaces = match raw.as_deref() {
        Some("true") => Vec::new(),
        Some(raw) if raw.starts_with('[') => match squeal_json::parse(raw) {
            Ok(Value::Array(items)) => items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_owned))
                .collect(),
            _ => return Ok(None),
        },
        _ => return Ok(None),
    };
    let command = s
        .meta(&meta_key("install-command.", wt))?
        .filter(|c| !c.is_empty());
    Ok(Some((workspaces, command)))
}

/// A configured group's lane without its activity (`GroupLaneCounts`).
pub struct GroupLane {
    pub name: String,
    pub at: String,
    pub head: Object,
    pub not_run: i64,
    pub stop_wait_ms: Option<f64>,
}

/// With a `checks` key: the group lanes, their pending work and whether a test group runs at
/// `edit`.
pub struct GroupParts {
    pub lanes: Vec<GroupLane>,
    pub lane_pending: Value,
    pub tests_at_edit: bool,
}

/// `HeaderPart`.
struct HeaderPart {
    counts: [i64; 4],
    file_level_counts: [i64; 4],
    inherited_count: i64,
    inherited_file_level_count: i64,
    imported_count: i64,
    /// `(pending, unknown)`.
    without_checks: (i64, i64),
    not_current: Object,
    listed: bool,
    slow_pending: Option<Value>,
    slow_lane: Option<LaneCounts>,
    groups: Option<GroupParts>,
}

impl HeaderPart {
    fn of(
        states: &WorktreeStates,
        keys: &[KeyRow],
        policy: Option<&dyn PolicyView>,
        held: &HashSet<String>,
        on_request: &HashSet<String>,
        collation: &Collation,
    ) -> Self {
        let view = policy.and_then(|p| p.slow().map(|_| p));
        let shown = policy.is_some_and(|p| p.checks());
        let slow_lane = view.map(|p| {
            let in_lane = |f: &TestFileRef| p.is_slow(f);
            lane_counts(states, &classify_slow(states, keys, &in_lane))
        });
        let owned = slow_lane
            .as_ref()
            .is_some_and(|lane| lane.test_files > 0 || keys.is_empty() || !shown);
        let mut part = HeaderPart {
            counts: [0; 4],
            file_level_counts: [0; 4],
            inherited_count: 0,
            inherited_file_level_count: 0,
            imported_count: 0,
            without_checks: files_without_checks(states, keys),
            not_current: not_current(states, keys, held, on_request),
            listed: !keys.is_empty(),
            slow_pending: view.map(|p| {
                count_slow_pending(states, keys, &|f: &TestFileRef| p.is_slow(f), collation)
            }),
            slow_lane: if owned { slow_lane } else { None },
            groups: None,
        };
        count_states(states, &mut part);
        if let Some(policy) = policy.filter(|_| shown) {
            let in_group_lane = |f: &TestFileRef| policy.group_of(f) != TESTS_GROUP;
            part.groups = Some(GroupParts {
                lanes: group_lane_counts(states, keys, policy),
                lane_pending: count_slow_pending(states, keys, &in_group_lane, collation),
                tests_at_edit: tests_at_edit(policy, keys),
            });
        }
        part
    }
}

fn count_states(states: &WorktreeStates, part: &mut HeaderPart) {
    for group in &states.groups {
        if group.kind == Kind::Setup {
            continue;
        }
        let n = group.count;
        part.counts[group.validity.index()] += n;
        if group.kind == Kind::File {
            part.file_level_counts[group.validity.index()] += n;
        }
        if group.validity != Validity::Current {
            continue;
        }
        match group.origin {
            Some(Origin::Inherited { .. }) => {
                part.inherited_count += n;
                if group.kind == Kind::File {
                    part.inherited_file_level_count += n;
                }
            }
            Some(Origin::Imported { .. }) => part.imported_count += n,
            _ => {}
        }
    }
}

/// `countFilesWithoutChecks`: `(pending, unknown)`.
fn files_without_checks(states: &WorktreeStates, keys: &[KeyRow]) -> (i64, i64) {
    let (mut pending, mut unknown) = (0, 0);
    for row in keys {
        if states.file(&row.test_file.id()).is_some() {
            continue;
        }
        if row.key.is_some() && row.pending.is_some() {
            pending += 1;
        } else {
            unknown += 1;
        }
    }
    (pending, unknown)
}

/// `notCurrentOf`: `testFileCounts`, `testFilesByPhase`, `testsByPhase`.
fn not_current(
    states: &WorktreeStates,
    keys: &[KeyRow],
    open: &HashSet<String>,
    on_request: &HashSet<String>,
) -> Object {
    let mut files = [0i64; 4];
    let (mut f_running, mut f_queued, mut f_on_request) = (0, 0, 0);
    for row in keys {
        let id = row.test_file.id();
        let own = states.file(&id).map(|f| &f.checks);
        let class = class_of(Some(row), own);
        files[class.index()] += 1;
        if class != Validity::Pending {
            continue;
        }
        let running = open.contains(&id)
            || row.pending == Some(Phase::Running)
            || own.is_some_and(|o| o.running);
        if running {
            f_running += 1;
        } else if on_request.contains(&id) {
            f_on_request += 1;
        } else {
            f_queued += 1;
        }
    }
    let (mut t_running, mut t_queued, mut t_on_request) = (0, 0, 0);
    let phases = file_phases(keys);
    for (id, file) in &states.files {
        let (queued, running) = phases_of(
            file.pending[Kind::Test.index()],
            open.contains(id),
            phases.get(id).copied().flatten(),
        );
        if on_request.contains(id) {
            t_on_request += queued;
        } else {
            t_queued += queued;
        }
        t_running += running;
    }
    let mut o = Object::new();
    o.insert("testFileCounts", validity_counts(&files));
    o.insert(
        "testFilesByPhase",
        by_phase([("running", f_running), ("queued", f_queued)], f_on_request),
    );
    o.insert(
        "testsByPhase",
        by_phase([("running", t_running), ("queued", t_queued)], t_on_request),
    );
    o
}

/// Each key row's phase by `testFileId` (`new Map(keys.map(...))`).
pub(crate) fn file_phases(keys: &[KeyRow]) -> std::collections::HashMap<String, Option<Phase>> {
    keys.iter()
        .map(|row| (row.test_file.id(), row.pending))
        .collect()
}

/// How many pending slow files the `Affected checks` line names.
const SLOW_FILES_NAMED: usize = 3;

/// `countSlowPending`: the pending work of the files `is_slow` holds.
pub(crate) fn count_slow_pending(
    states: &WorktreeStates,
    keys: &[KeyRow],
    is_slow: &dyn Fn(&TestFileRef) -> bool,
    collation: &Collation,
) -> Value {
    let mut files: Vec<(String, TestFileRef)> = Vec::new();
    let mut put = |id: String, file: TestFileRef| match files.iter_mut().find(|(i, _)| *i == id) {
        Some(entry) => entry.1 = file,
        None => files.push((id, file)),
    };
    let mut checks = 0;
    for (id, file) in &states.files {
        if !is_slow(&file.test_file) {
            continue;
        }
        let pending: i64 = file.pending.iter().map(|p| p.total()).sum();
        if pending == 0 {
            continue;
        }
        checks += pending;
        put(id.clone(), file.test_file.clone());
    }
    let mut without = 0;
    for row in keys {
        let id = row.test_file.id();
        if states.file(&id).is_some()
            || row.key.is_none()
            || row.pending.is_none()
            || !is_slow(&row.test_file)
        {
            continue;
        }
        without += 1;
        put(id, row.test_file.clone());
    }
    let count = files.len() as i64;
    let mut named: Vec<TestFileRef> = files.into_iter().map(|(_, f)| f).collect();
    named.sort_by(|a, b| {
        collation
            .compare(&a.path, &b.path)
            .then_with(|| collation.compare(&a.project, &b.project))
    });
    named.truncate(SLOW_FILES_NAMED);
    let mut o = Object::new();
    o.insert("testFiles", count);
    o.insert("checks", checks);
    o.insert("testFilesWithoutChecks", without);
    if !named.is_empty() {
        o.insert(
            "files",
            Value::Array(named.iter().map(TestFileRef::json).collect()),
        );
    }
    Value::Object(o)
}

/// `groupLaneCounts`: each configured tests group's lane, without its activity.
fn group_lane_counts(
    states: &WorktreeStates,
    keys: &[KeyRow],
    policy: &dyn PolicyView,
) -> Vec<GroupLane> {
    let wait = policy.stop_wait_bound_ms();
    policy
        .groups()
        .iter()
        .filter(|g| g.index.is_some() && g.select == "tests")
        .map(|group| {
            let in_lane = |f: &TestFileRef| policy.group_of(f) == group.name;
            let counts = lane_counts(states, &classify_group(states, keys, &in_lane));
            let mut head = Object::new();
            head.insert("name", group.name.as_str());
            head.insert("at", group.at.as_str());
            head.insert(
                "after",
                Value::Array(group.after.iter().map(Value::from).collect()),
            );
            head.insert("quietMs", group.quiet_ms);
            counts.into_object(&mut head);
            GroupLane {
                name: group.name.clone(),
                at: group.at.clone(),
                head,
                not_run: counts.not_run,
                stop_wait_ms: group.stop_requires.then_some(wait),
            }
        })
        .collect()
}

/// `testsAtEdit`: a tests group runs at `edit` and owns a listed file, or is configured.
pub fn tests_at_edit(policy: &dyn PolicyView, listed: &[KeyRow]) -> bool {
    let owns = |name: &str| {
        listed
            .iter()
            .any(|row| policy.group_of(&row.test_file) == name)
    };
    policy.groups().iter().any(|group| {
        group.at == "edit"
            && group.select != "lint"
            && (group.index.is_some()
                || (group.name == TESTS_GROUP && listed.is_empty())
                || owns(&group.name))
    })
}

/// How many files outside a request a request-only group names.
const NAMED_OUTSIDE: usize = 3;

/// `groupTiersOf`: each configured group's line.
fn group_tiers(
    reads: &LaneReads<'_, '_>,
    keys: &[KeyRow],
    policy: &dyn PolicyView,
    lanes: &[GroupLane],
    inputs: &Inputs<'_>,
    queue_known: bool,
) -> Result<Value, StoreError> {
    let any_held = lanes
        .iter()
        .any(|lane| crate::input::held_until_asked(&lane.at));
    let mut out = Vec::new();
    for lane in lanes {
        let in_lane = |f: &TestFileRef| policy.group_of(f) == lane.name;
        let (asked, outside) = if any_held && crate::input::held_until_asked(&lane.at) {
            let narrow = &reads.requests()?.narrow;
            let mut asked = 0;
            let mut outside = Vec::new();
            for row in keys
                .iter()
                .filter(|r| r.pending.is_some() && in_lane(&r.test_file))
            {
                let is_asked = row
                    .key
                    .as_ref()
                    .is_some_and(|key| narrow.get(&row.test_file.id()) == Some(key));
                if is_asked {
                    asked += 1;
                } else {
                    outside.push(row.test_file.path.clone());
                }
            }
            (asked, outside)
        } else {
            (0, Vec::new())
        };
        let few = lane.at == "manual" && !outside.is_empty() && outside.len() <= NAMED_OUTSIDE;
        let mut o = lane.head.clone();
        let activity = live_activity(reads, keys, &in_lane, &lane.name, inputs.probes)?;
        o.insert("activity", activity);
        if let Some(wait) = lane.stop_wait_ms {
            o.insert("stopWaitMs", wait);
        }
        if asked != 0 {
            o.insert("requested", asked);
        }
        if few {
            o.insert(
                "pendingOutside",
                Value::Array(outside.into_iter().map(Value::from).collect()),
            );
        }
        if !queue_known && lane.not_run > 0 {
            o.insert(QUEUE_UNKNOWN, true);
        }
        out.push(Value::Object(o));
    }
    Ok(Value::Array(out))
}

/// `onRequestFiles`: the queued files of a group held until asked that no request asks for.
fn on_request_files(
    s: &Snapshot<'_>,
    wt: &str,
    keys: &[KeyRow],
    policy: Option<&dyn PolicyView>,
    reads: &LaneReads<'_, '_>,
) -> Result<HashSet<String>, StoreError> {
    let mut out = HashSet::new();
    let Some(policy) = policy.filter(|p| p.checks()) else {
        return Ok(out);
    };
    let held: Vec<&str> = policy
        .groups()
        .iter()
        .filter(|g| g.index.is_some() && g.select == "tests" && g.held_until_asked())
        .map(|g| g.name.as_str())
        .collect();
    if held.is_empty() || run_all_open(s, wt)? {
        return Ok(out);
    }
    let requests = reads.requests()?;
    let waiting: Vec<&str> = held
        .into_iter()
        .filter(|name| !requests.requested.contains(*name))
        .collect();
    if waiting.is_empty() {
        return Ok(out);
    }
    for row in keys {
        if row.pending != Some(Phase::Queued) || !waiting.contains(&policy.group_of(&row.test_file))
        {
            continue;
        }
        let id = row.test_file.id();
        let at_key = |asks: &std::collections::HashMap<String, String>| {
            row.key
                .as_ref()
                .is_some_and(|key| asks.get(&id) == Some(key))
        };
        if at_key(&requests.narrow) || at_key(&requests.commit) {
            continue;
        }
        out.insert(id);
    }
    Ok(out)
}

/// `runAllOpen`: a `run --all` the daemon owes or still runs.
fn run_all_open(s: &Snapshot<'_>, wt: &str) -> Result<bool, StoreError> {
    let Some(progress) = crate::checkpoint::read_progress(s, wt)? else {
        return Ok(false);
    };
    if progress["kind"] != "run-all" {
        return Ok(false);
    }
    if progress.get("owed").is_some() {
        return Ok(true);
    }
    let id = progress["id"].as_str().unwrap_or("");
    Ok(checkpoint_by_id(s, id)?.is_some_and(|(record, _)| record.end.is_none()))
}
