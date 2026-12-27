//! The `code` block (`codeStatusOf` in `src/core/status/code-status.ts`, `coverageStatusOf` in
//! `src/core/code/crap/status.ts`), read through `squeal-code`'s code store readers.

use std::path::Path;

use squeal_code::CodeReads;
use squeal_code::coverage::read_summary;
use squeal_code::since::{CodeSince, SinceScope, code_since, is_own};
use squeal_code::store::{CodeFile, CodeState, Measure, Outcome};
use squeal_code::told::{read_uncountable, uncountable_files};
use squeal_json::{JsString, Object, Value};
use squeal_store::repos::ShellSession;
use squeal_store::{ReadOptions, Snapshot, StoreError, StoreKind};

use crate::inputs::CodePolicy;

/// How the code store stood: read, missing, or unreadable (newer, older, damaged, busy).
enum Read {
    Block(Object),
    Missing,
    Unreadable,
}

/// `codeStatusOf`: `{ code }` while `complexity.enabled` is on and the worktree has a common dir
/// (`code_store` is its `code.sqlite`); nothing while off, or when the store cannot be read. An
/// older store, which TypeScript migrates in place, is unreadable here (spec 032 D8).
pub fn code_status(
    main: &Snapshot<'_>,
    worktree_id: &str,
    code_store: Option<&Path>,
    policy: &CodePolicy,
    shell: &ShellSession,
) -> Object {
    let mut out = Object::new();
    if !policy.complexity_enabled {
        return out;
    }
    let Some(path) = code_store else {
        return out;
    };
    let coverage_on = policy.coverage_enabled && policy.complexity_enabled;
    let without: Vec<Value> = if coverage_on {
        Vec::new()
    } else {
        [
            (policy.file_sets_crap, "crap.enabled"),
            (policy.file_sets_untested, "coverage.untested"),
        ]
        .into_iter()
        .filter(|(set, _)| *set)
        .map(|(_, key)| Value::from(key))
        .collect()
    };
    // One attempt, as `codeSource` opens it: a store locked past the busy timeout leaves the
    // section out (review wave 2d B2).
    let read = match squeal_store::read_with(path, StoreKind::Code, ReadOptions::ONCE, |code| {
        block(main, worktree_id, code, policy, coverage_on, shell)
    }) {
        Ok(Some(block)) => Read::Block(block),
        Ok(None) => Read::Unreadable,
        Err(StoreError::Missing { .. }) => Read::Missing,
        Err(_) => Read::Unreadable,
    };
    let mut block = match read {
        Read::Unreadable => return out,
        Read::Block(block) => block,
        Read::Missing => {
            let mut zero = Object::new();
            zero.insert("v", 1);
            zero.insert("threshold", policy.threshold.clone());
            for key in ["over", "sinceRegistration"] {
                zero.insert(key, 0);
            }
            zero.insert("since", Value::Null);
            for key in ["pending", "files", "unknown"] {
                zero.insert(key, 0);
            }
            zero
        }
    };
    if !without.is_empty() {
        block.insert("withoutCoverage", Value::Array(without));
    }
    out.insert("code", block);
    out
}

/// The block from an open code store; `None` where TypeScript's read throws (its `withCode`
/// then gives no block).
fn block(
    main: &Snapshot<'_>,
    worktree_id: &str,
    store: &Snapshot<'_>,
    policy: &CodePolicy,
    coverage_on: bool,
    shell: &ShellSession,
) -> Result<Option<Object>, StoreError> {
    let code = &CodeReads::new(store);
    // Nothing below asks for one that passes.
    let states = code.states_not_passing(worktree_id)?;
    let count = |measure: Measure, outcome: Outcome| {
        let n = states
            .iter()
            .filter(|s| s.measure == measure && s.outcome == outcome)
            .count();
        i64::try_from(n).unwrap_or(i64::MAX)
    };
    // A failed read of the main store inside the code read loses the block, as in TypeScript.
    let Ok(since) = code_since(main, worktree_id, shell) else {
        return Ok(None);
    };
    let (done, total, uncountable) = counting(code, store, worktree_id)?;
    let went = match &since {
        None => 0,
        Some(since) => went_over(code, worktree_id, &states, since)?,
    };
    let mut out = Object::new();
    out.insert("v", 1);
    out.insert("threshold", policy.threshold.clone());
    out.insert("over", count(Measure::Complexity, Outcome::Fail));
    out.insert("sinceRegistration", went);
    out.insert(
        "since",
        match since.map(|s| s.scope) {
            None => Value::Null,
            Some(SinceScope::Session) => Value::from("session"),
            Some(SinceScope::Oldest) => Value::from("oldest"),
        },
    );
    out.insert("pending", total - done);
    out.insert("files", total);
    out.insert("unknown", count(Measure::Complexity, Outcome::Unknown));
    if uncountable != 0 {
        out.insert("uncountable", uncountable);
    }
    if coverage_on {
        match coverage(code, worktree_id, policy, &count)? {
            Some(Ok(coverage)) => out.insert("coverage", coverage),
            Some(Err(())) => return Ok(None),
            None => {}
        }
    }
    Ok(Some(out))
}

/// `countingOf`: the included files counted, to count, and that could not be counted.
fn counting(
    code: &CodeReads<'_, '_>,
    store: &Snapshot<'_>,
    worktree_id: &str,
) -> Result<(i64, i64, i64), StoreError> {
    let files: Vec<CodeFile> = code
        .files(worktree_id)?
        .into_iter()
        .filter(|f| !f.too_big)
        .collect();
    let spent = uncountable_files(code, &read_uncountable(code, worktree_id)?, &files)?;
    let pending = uncounted(store, worktree_id)?
        .iter()
        .filter(|path| !spent.contains_key(*path))
        .count();
    let n = |v: usize| i64::try_from(v).unwrap_or(i64::MAX);
    let total = n(files.len()) - n(spent.len());
    Ok((total - n(pending), total, n(spent.len())))
}

/// `files.uncounted(worktreeId)`'s paths (`src/core/code/store/counts.ts`): the files not too big
/// whose blob has no count, by one query as TypeScript's, through `counts_keys` when the store
/// has it. Decoding every file's count instead took most of `status`'s time on a large store.
fn uncounted(store: &Snapshot<'_>, worktree_id: &str) -> Result<Vec<String>, StoreError> {
    let conn = store.connection();
    let keyed = conn
        .prepare(
            "SELECT 1 AS found FROM sqlite_master WHERE type = 'index' AND name = 'counts_keys'",
        )
        .and_then(|mut s| s.exists([]))
        .map_err(|e| store.error(e))?;
    let counts = if keyed {
        "counts c INDEXED BY counts_keys"
    } else {
        "counts c"
    };
    let sql = format!(
        "SELECT f.path AS path FROM files f WHERE f.worktree_id = ?1 AND f.too_big = 0 AND NOT EXISTS (
           SELECT 1 FROM {counts} WHERE c.blob = f.blob AND c.language = f.language
             AND c.counter_version = f.counter_version)"
    );
    let mut statement = conn.prepare(&sql).map_err(|e| store.error(e))?;
    let rows = statement
        .query_map([worktree_id], |row| row.get::<_, String>("path"))
        .map_err(|e| store.error(e))?;
    rows.collect::<Result<_, _>>().map_err(|e| store.error(e))
}

/// `wentOverSince(code, worktreeId, since).length`: the failing complexity states whose last
/// transition went to `fail` in `since`'s revisions.
fn went_over(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    states: &[CodeState],
    since: &CodeSince,
) -> Result<i64, StoreError> {
    let mut n = 0;
    for s in states
        .iter()
        .filter(|s| s.measure == Measure::Complexity && s.outcome == Outcome::Fail)
    {
        let last = code.last_transition(worktree_id, &s.check, Measure::Complexity)?;
        #[allow(clippy::cast_precision_loss)]
        if last
            .is_some_and(|t| t.to == Some(Outcome::Fail) && is_own(&since.bound, t.revision as f64))
        {
            n += 1;
        }
    }
    Ok(n)
}

/// `coverageStatusOf`: `None` before the coverage step judged here; `Err` where TypeScript's
/// read of a summary file entry throws (`null` read as an object).
fn coverage(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    policy: &CodePolicy,
    count: &dyn Fn(Measure, Outcome) -> i64,
) -> Result<Option<Result<Object, ()>>, StoreError> {
    let Some(summary) = read_summary(code, worktree_id)? else {
        return Ok(None);
    };
    let Some(files) = summary.get("files").and_then(Value::as_object) else {
        return Ok(None);
    };
    if files.iter().any(|(_, f)| f.is_null()) {
        return Ok(Some(Err(())));
    }
    let member = |f: &Value, key: &str| f.as_object().and_then(|o| o.get(key)).cloned();
    let waiting = |reason: &str| {
        let n = files
            .iter()
            .filter(|(_, f)| {
                member(f, "state")
                    .and_then(|s| s.as_str().map(str::to_owned))
                    .as_deref()
                    == Some("pending")
                    && member(f, "reason")
                        .and_then(|r| r.as_str().map(str::to_owned))
                        .as_deref()
                        == Some(reason)
            })
            .count();
        i64::try_from(n).unwrap_or(i64::MAX)
    };
    let mut causes = Object::new();
    for (_, f) in files.iter() {
        if member(f, "state").as_ref().and_then(Value::as_str) != Some("unknown") {
            continue;
        }
        let cause = property_key(member(f, "cause").as_ref());
        let n = causes
            .iter()
            .find(|(key, _)| **key == cause)
            .and_then(|(_, n)| n.as_i64())
            .unwrap_or(0);
        causes.insert(cause, n + 1);
    }
    let mut out = Object::new();
    out.insert("v", 1);
    out.insert("threshold", policy.crap_threshold.clone());
    out.insert("crap", count(Measure::Crap, Outcome::Fail));
    out.insert("uncovered", count(Measure::Uncovered, Outcome::Fail));
    out.insert("files", i64::try_from(files.len()).unwrap_or(i64::MAX));
    out.insert("waitingForRuns", waiting("run"));
    out.insert("waitingForRecords", waiting("record"));
    let imports = waiting("imports");
    if imports != 0 {
        let test_files = summary
            .get("withoutImports")
            .filter(|v| !v.is_null())
            .cloned()
            .unwrap_or(Value::Int(0));
        let mut wait = Object::new();
        wait.insert("files", imports);
        wait.insert("testFiles", test_files);
        out.insert("waitingForImports", wait);
    }
    out.insert("unknown", causes);
    if !policy.not_read.is_empty() {
        let not_read: Vec<Value> = policy.not_read.iter().map(Value::from).collect();
        out.insert("notRead", not_read);
    }
    let measures: Vec<&str> = [
        (policy.crap_enabled, "crap"),
        (policy.coverage_untested, "uncovered"),
    ]
    .into_iter()
    .filter_map(|(on, m)| on.then_some(m))
    .collect();
    if measures.len() != 2 {
        out.insert(
            "checks",
            measures.into_iter().map(Value::from).collect::<Vec<_>>(),
        );
    }
    Ok(Some(Ok(out)))
}

/// A value as a property key (`ToPropertyKey`), for the values a summary holds; a string keeps
/// its lone surrogates.
fn property_key(value: Option<&Value>) -> JsString {
    match value {
        None => JsString::from("undefined"),
        Some(value) => crate::imports::js::string_of(value),
    }
}
