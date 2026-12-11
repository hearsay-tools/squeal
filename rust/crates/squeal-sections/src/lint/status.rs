//! `lintStatus`'s read of an open lint store: `countsOf`, `awaitingPause`, `awaitingRun`,
//! `wentToFail`, `progressOf` and `reasonsOf` (`src/core/lint/surface/snapshot.ts`, `report.ts`).

use std::collections::HashMap;

use squeal_code::since::{CodeBound, is_own};
use squeal_json::{JsString, Object, Value};
use squeal_store::{Snapshot, StoreError};

use super::LintInputs;
use super::records::{self, Held, HeldPaths, pause_releases, scopes};
use super::rows::{self, LintState, check_name};

/// The status block, its fields in `lintStatus`'s order.
pub fn read(
    lint: &Snapshot<'_>,
    inputs: &LintInputs<'_>,
    since: Option<&CodeBound>,
    scope: Value,
) -> Result<Value, StoreError> {
    let wt = inputs.worktree_id;
    let states = rows::states(lint, wt)?;
    let linting = progress_of(lint, wt, &states, inputs.now_ms)?;
    let went = match since {
        None => 0,
        Some(bound) => went_to_fail(lint, wt, &states, bound)?,
    };
    let awaiting_pause: i64 = awaiting(lint, wt, &states, |h| pause_releases(&h.at))?
        .iter()
        .map(|(_, n)| n)
        .sum();
    let awaiting_run = awaiting(lint, wt, &states, |h| h.at == "manual")?;
    let mut block = Object::new();
    block.insert("v", 1i64);
    counts_of(&mut block, &states, inputs);
    if awaiting_pause != 0 {
        block.insert("awaitingPause", awaiting_pause);
    }
    if !awaiting_run.is_empty() {
        let groups = awaiting_run
            .into_iter()
            .map(|(group, checks)| squeal_json::object! { "group" => group, "checks" => checks })
            .collect();
        block.insert("awaitingRun", Value::Array(groups));
    }
    block.insert("sinceRegistration", went);
    block.insert("since", scope);
    if let Some(linting) = linting {
        block.insert("linting", linting);
    }
    reasons_of(&mut block, lint, wt)?;
    Ok(Value::Object(block))
}

/// A current failure: `fail` at the current key, not stale (`isCurrentFail`).
fn is_current_fail(s: &LintState) -> bool {
    s.outcome == "fail" && !s.stale
}

/// `countsOf`: files, failing, pending, stale, unknown, and the unknown files by reason, the most
/// first, then by `localeCompare`.
fn counts_of(block: &mut Object, states: &[LintState], inputs: &LintInputs<'_>) {
    let mut reasons: Vec<(String, i64)> = Vec::new();
    for s in states.iter().filter(|s| s.outcome == "unknown") {
        let reason = s.reason.as_deref().unwrap_or("no reason recorded");
        match reasons.iter_mut().find(|(r, _)| r == reason) {
            Some((_, n)) => *n += 1,
            None => reasons.push((reason.to_owned(), 1)),
        }
    }
    reasons.sort_by(|a, b| {
        b.1.cmp(&a.1)
            .then_with(|| inputs.collation.compare(&a.0, &b.0))
    });
    let count = |f: &dyn Fn(&LintState) -> bool| states.iter().filter(|s| f(s)).count() as i64;
    block.insert("files", states.len() as i64);
    block.insert("failing", count(&is_current_fail));
    block.insert("pending", count(&|s| s.outcome == "pending"));
    block.insert("stale", count(&|s| s.stale));
    block.insert("unknown", count(&|s| s.outcome == "unknown"));
    let reasons = reasons
        .into_iter()
        .map(|(reason, files)| squeal_json::object! { "reason" => reason, "files" => files })
        .collect();
    block.insert("reasons", Value::Array(reasons));
}

/// `awaiting`: the pending checks a hold `which` picks keeps from linting, by holding group, in
/// the order the groups were first counted.
fn awaiting(
    lint: &Snapshot<'_>,
    wt: &str,
    states: &[LintState],
    which: impl Fn(&Held) -> bool,
) -> Result<Vec<(JsString, i64)>, StoreError> {
    let mut by_group: Vec<(JsString, i64)> = Vec::new();
    for (tool, scope) in scopes(wt) {
        let Some(group) = records::held(lint, &scope)?.map(|h| h.group) else {
            continue;
        };
        let held = HeldPaths::of(lint, &scope, &which)?;
        for s in states
            .iter()
            .filter(|s| s.tool == tool && s.outcome == "pending")
        {
            if !held.holds(&s.path) {
                continue;
            }
            match by_group.iter_mut().find(|(g, _)| *g == group) {
                Some((_, n)) => *n += 1,
                None => by_group.push((group.clone(), 1)),
            }
        }
    }
    Ok(by_group)
}

/// `anyKeyed`: whether any tool's pass has keyed the worktree once.
fn any_keyed(lint: &Snapshot<'_>, wt: &str) -> Result<bool, StoreError> {
    for (_, scope) in scopes(wt) {
        if records::has_cursor(lint, &scope)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// `progressOf`: `linting, N of M files` while no tool has keyed, or a keying's quiet files wait
/// to lint; `None` once they are linted. A held check leaves the total.
fn progress_of(
    lint: &Snapshot<'_>,
    wt: &str,
    states: &[LintState],
    now_ms: f64,
) -> Result<Option<Value>, StoreError> {
    let pending: Vec<&LintState> = states.iter().filter(|s| s.outcome == "pending").collect();
    let mut held = 0i64;
    let mut waiting = false;
    for (tool, scope) in scopes(wt) {
        let quiet = records::quiet(lint, &scope)?;
        let holds = HeldPaths::of(lint, &scope, |_| true)?;
        for s in pending.iter().filter(|s| s.tool == tool) {
            if holds.holds(&s.path) {
                held += 1;
            } else {
                waiting = waiting || quiet.contains(&s.path);
            }
        }
    }
    if any_keyed(lint, wt)? && !waiting {
        return Ok(None);
    }
    let mut progress = Object::new();
    progress.insert("done", (states.len() - pending.len()) as i64);
    progress.insert("total", states.len() as i64 - held);
    if let Some(wait) = cpu_wait_of(lint, wt, now_ms)? {
        let mut cpu = Object::new();
        cpu.insert("since", wait.since);
        cpu.insert("busy", wait.busy);
        cpu.insert("limit", wait.limit);
        cpu.insert("cause", wait.cause);
        progress.insert("cpuWait", Value::Object(cpu));
    }
    Ok(Some(Value::Object(progress)))
}

/// `cpuWaitOf`: the wait that started first, ESLint's on a tie.
fn cpu_wait_of(
    lint: &Snapshot<'_>,
    wt: &str,
    now_ms: f64,
) -> Result<Option<records::CpuWait>, StoreError> {
    let mut found: Option<records::CpuWait> = None;
    for (_, scope) in scopes(wt) {
        let Some(wait) = records::cpu_wait(lint, &scope, now_ms)? else {
            continue;
        };
        let since = |w: &records::CpuWait| records::number(&w.since).unwrap_or(f64::NAN);
        if found.as_ref().is_none_or(|f| since(&wait) < since(f)) {
            found = Some(wait);
        }
    }
    Ok(found)
}

/// `wentToFail(...).length`: the current failures whose transition into `fail` after the last
/// keying's cut is in the bound's own revisions, their last transition leaving them failing.
fn went_to_fail(
    lint: &Snapshot<'_>,
    wt: &str,
    states: &[LintState],
    since: &CodeBound,
) -> Result<i64, StoreError> {
    let failing: Vec<&LintState> = states.iter().filter(|s| is_current_fail(s)).collect();
    if failing.is_empty() {
        return Ok(0);
    }
    let cut = records::keying_transition(lint, wt)?.unwrap_or(0.0);
    let mut into: HashMap<String, f64> = HashMap::new();
    for t in rows::transitions_after(lint, wt, cut)? {
        if t.kind == "first-seen-fail" || t.kind == "pass-to-fail" {
            into.insert(check_name(&t.path, &t.tool), t.revision);
        }
    }
    let last: HashMap<String, String> = rows::transitions_latest(lint, wt)?
        .into_iter()
        .map(|t| (check_name(&t.path, &t.tool), t.kind))
        .collect();
    const LEAVES_FAIL: [&str; 3] = ["first-seen-fail", "pass-to-fail", "fail-changed"];
    Ok(failing
        .iter()
        .filter(|s| {
            let name = s.name();
            let (Some(revision), Some(kind)) = (into.get(&name), last.get(&name)) else {
                return false;
            };
            LEAVES_FAIL.contains(&kind.as_str()) && is_own(since, *revision)
        })
        .count() as i64)
}

/// `reasonsOf`: `off` only while no tool lints, `toolsOff` the other off tools' reasons (a tool
/// not installed left out), `failed` the first tool's failed keying.
fn reasons_of(block: &mut Object, lint: &Snapshot<'_>, wt: &str) -> Result<(), StoreError> {
    let mut offs: Vec<String> = Vec::new();
    let mut lints = false;
    let mut failed: Option<String> = None;
    for (_, scope) in scopes(wt) {
        match records::meta(lint, &format!("lint-off:{scope}"))? {
            Some(off) => offs.push(off),
            None => lints = lints || records::has_cursor(lint, &scope)?,
        }
        if failed.is_none() {
            failed = records::meta(lint, &format!("lint-failed:{scope}"))?;
        }
    }
    let shown: Vec<String> = offs.iter().filter(|r| !not_installed(r)).cloned().collect();
    let (off, tools_off) = if lints {
        (None, shown)
    } else {
        let mut all = shown
            .into_iter()
            .chain(offs.into_iter().filter(|r| not_installed(r)));
        let off = all.next();
        (off, all.filter(|r| !not_installed(r)).collect())
    };
    if let Some(off) = off {
        block.insert("off", off);
    }
    if !tools_off.is_empty() {
        let list = tools_off.into_iter().map(Value::from).collect();
        block.insert("toolsOff", Value::Array(list));
    }
    if let Some(failed) = failed {
        block.insert("failed", failed);
    }
    Ok(())
}

/// `isNotInstalled`: `/^no (ESLint|oxlint) installed in /`.
fn not_installed(reason: &str) -> bool {
    ["no ESLint installed in ", "no oxlint installed in "]
        .iter()
        .any(|prefix| reason.starts_with(prefix))
}
