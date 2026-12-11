//! What the consumers were told, and the files the complexity pass could not judge
//! (`src/core/delivery/code-told.ts`, `src/core/code/pass/failed.ts`, `too-big.ts`).

use std::collections::{HashMap, HashSet};

use squeal_json::Value;
use squeal_store::StoreError;
use squeal_store::repos::Consumer;

use crate::since::{CodeBound, is_own};
use crate::store::{CodeCheck, CodeFile, CodeReads, CodeState, Measure, Outcome, Told};
use crate::utf16_cmp;

/// `toldOver`: the failing states of `measures` that any of `consumers` was told of in full, a
/// measure after another, each in the store's order.
pub fn told_over(
    code: &CodeReads<'_, '_>,
    states: &[CodeState],
    consumers: &[Consumer],
    measures: &[Measure],
) -> Result<Vec<CodeState>, StoreError> {
    let mut told: HashSet<(CodeCheck, Measure)> = HashSet::new();
    for consumer in consumers {
        for v in code.views(consumer)? {
            if measures.contains(&v.measure) && v.told != Told::Count {
                told.insert((v.check, v.measure));
            }
        }
    }
    if told.is_empty() {
        return Ok(Vec::new());
    }
    let told = &told;
    Ok(measures
        .iter()
        .flat_map(|&m| {
            states.iter().filter(move |s| {
                s.measure == m && s.outcome == Outcome::Fail && told.contains(&(s.check.clone(), m))
            })
        })
        .cloned()
        .collect())
}

/// The record of the files the counter failed on (`readUncountable`): by path, the stored value,
/// in the object's property order.
pub type FailedCounts = Vec<(String, Value)>;

/// `readUncountable`: code meta `uncountable:<worktree>`; empty when missing or not JSON. A JSON
/// `null` there is refused, as `Object.entries(null)` throws.
pub fn read_uncountable(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
) -> Result<FailedCounts, StoreError> {
    let key = format!("uncountable:{worktree_id}");
    let Some(text) = code.meta(&key)? else {
        return Ok(Vec::new());
    };
    Ok(match squeal_json::parse(&text) {
        Ok(Value::Object(object)) => object
            .iter()
            .map(|(k, v)| (k.to_string_lossy().into_owned(), v.clone()))
            .collect(),
        Ok(Value::Array(items)) => items
            .into_iter()
            .enumerate()
            .map(|(i, v)| (i.to_string(), v))
            .collect(),
        Ok(Value::Null) => {
            return Err(StoreError::Decode {
                store: std::path::PathBuf::from(key),
                column: "meta".into(),
                reason: "uncountable record is null".into(),
            });
        }
        _ => Vec::new(),
    })
}

/// `spentFailure`: the failure recorded at the file's blob with no retry to come.
fn spent<'a>(failed: &'a FailedCounts, file: &CodeFile) -> Option<&'a Value> {
    let (_, f) = failed.iter().rev().find(|(path, _)| *path == file.path)?;
    let same_blob = f.get("blob").and_then(Value::as_str) == Some(file.blob.as_str());
    (same_blob && f.get("retryAt").is_some_and(Value::is_null)).then_some(f)
}

/// `uncountableFiles`: the files of `files` the counter failed on at every attempt, with no count
/// stored for their blob, and their failure.
pub fn uncountable_files(
    code: &CodeReads<'_, '_>,
    failed: &FailedCounts,
    files: &[CodeFile],
) -> Result<HashMap<String, Value>, StoreError> {
    let mut out = HashMap::new();
    if failed.is_empty() {
        return Ok(out);
    }
    for file in files {
        if let Some(f) = spent(failed, file)
            && code.count(file)?.is_none()
        {
            out.insert(file.path.clone(), f.clone());
        }
    }
    Ok(out)
}

/// `readTooBigEdits`: code meta `tooBigEdits:<worktree>`, `[path, revision]` pairs, a repeated path
/// keeping its first place and its last revision.
fn read_too_big_edits(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
) -> Result<Vec<(String, f64)>, StoreError> {
    let Some(text) = code.meta(&format!("tooBigEdits:{worktree_id}"))? else {
        return Ok(Vec::new());
    };
    let Ok(Value::Array(pairs)) = squeal_json::parse(&text) else {
        return Ok(Vec::new());
    };
    let mut out: Vec<(String, f64)> = Vec::new();
    for pair in &pairs {
        let (Some(path), Some(revision)) = (pair[0].as_str(), number(&pair[1])) else {
            continue;
        };
        match out.iter_mut().find(|(p, _)| p == path) {
            Some(entry) => entry.1 = revision,
            None => out.push((path.to_owned(), revision)),
        }
    }
    Ok(out)
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Real(x) => Some(*x),
        _ => None,
    }
}

/// A changed file not judged: its row, its edit's revision, and its failure when it could not be
/// counted (`None` for a file over `complexity.maxFileBytes`).
pub struct ChangedNotJudged {
    pub file: CodeFile,
    pub revision: f64,
    pub failure: Option<Value>,
}

/// `changedNotJudged`: each file too big or uncountable whose last edit is in one of `bounds`,
/// the newest edit first, then by path in code-unit order.
pub fn changed_not_judged(
    code: &CodeReads<'_, '_>,
    worktree_id: &str,
    bounds: &[CodeBound],
) -> Result<Vec<ChangedNotJudged>, StoreError> {
    if bounds.is_empty() {
        return Ok(Vec::new());
    }
    let own = |revision: Option<f64>| revision.is_some_and(|r| bounds.iter().any(|b| is_own(b, r)));
    let edited_at = |f: &Value| f.get("editedAt").and_then(number);
    let big = read_too_big_edits(code, worktree_id)?;
    let failed = read_uncountable(code, worktree_id)?;
    let paths: Vec<String> = big
        .iter()
        .filter(|(_, r)| own(Some(*r)))
        .map(|(p, _)| p.clone())
        .chain(
            failed
                .iter()
                .filter(|(_, f)| own(edited_at(f)))
                .map(|(p, _)| p.clone()),
        )
        .collect();
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let files = code.files_at(worktree_id, &paths)?;
    let spent = uncountable_files(code, &failed, &files)?;
    let mut out = Vec::new();
    for file in files {
        if file.too_big {
            let revision = big.iter().find(|(p, _)| *p == file.path).map(|(_, r)| *r);
            if let Some(revision) = revision.filter(|r| own(Some(*r))) {
                out.push(ChangedNotJudged {
                    file,
                    revision,
                    failure: None,
                });
            }
            continue;
        }
        let failure = spent.get(&file.path);
        if let Some(revision) = failure.and_then(edited_at).filter(|r| own(Some(*r))) {
            let failure = failure.cloned();
            out.push(ChangedNotJudged {
                file,
                revision,
                failure,
            });
        }
    }
    out.sort_by(|a, b| {
        b.revision
            .partial_cmp(&a.revision)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| utf16_cmp(&a.file.path, &b.file.path))
    });
    Ok(out)
}
