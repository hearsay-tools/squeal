//! Retry looks up the machine that actually produced each failure, never today's binding.
use super::*;
use rusqlite::OptionalExtension;
use squeal_json::{Object, object, parse};

pub(super) fn raw(tx: &rusqlite::Connection, key: &str) -> Result<Option<String>> {
    tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0))
        .optional()
}
pub(crate) fn read(tx: &rusqlite::Connection, key: &str) -> Result<Option<Value>> {
    Ok(raw(tx, key)?.and_then(|s| parse(&s).ok()))
}
pub(crate) fn put(tx: &Transaction<'_>, key: &str, v: Value) -> Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
        [key, &to_string(&v)],
    )?;
    Ok(())
}
pub(super) fn record(tx: &Transaction<'_>, b: &Captured) -> Result<()> {
    let mut files = Object::new();
    for c in &b.changes {
        if let Some(machine) = &c.remote
            && c.states.iter().any(|s| s.outcome == Outcome::Fail)
        {
            files.insert(c.file.id(), machine);
        }
    }
    if !files.is_empty() {
        let key = "failed-run-remotes";
        let prior = read(tx, key)?.unwrap_or(Value::Null);
        let mut runs = Object::new();
        if let Some(o) = prior.as_object() {
            for (id, values) in o.iter().skip(o.len().saturating_sub(1023)) {
                if let Some(values) = values.as_object() {
                    runs.insert(
                        id,
                        Value::Object(
                            values
                                .iter()
                                .filter(|(_, v)| v.as_js_str().is_some())
                                .map(|(k, v)| (k, v.clone()))
                                .collect(),
                        ),
                    );
                }
            }
        }
        runs.insert(&b.run.run_id, files);
        put(tx, key, runs.into())?;
    }
    let key = "unknown-runs";
    let mut rows = match read(tx, key)? {
        Some(Value::Array(rows)) => rows,
        _ => vec![],
    };
    let before = rows.len();
    let changed = b
        .changes
        .iter()
        .map(|c| &c.file)
        .collect::<std::collections::HashSet<_>>();
    rows.retain(|v| {
        v["worktreeId"] != b.run.worktree.as_str()
            || TestFileRef::from_json(&v["testFile"]).is_none_or(|f| !changed.contains(&f))
    });
    let removed = rows.len() != before;
    // `why` finds the log of the run that made a file unknown by this row.
    let not_run = b.not_run.clone().unwrap_or(Value::Null);
    for c in &b.changes {
        if let Some(s) = c
            .states
            .iter()
            .find(|s| s.check == Check::File && s.outcome == Outcome::Unknown)
            && let Some(summary) = &s.summary
        {
            rows.push(object!{"worktreeId"=>&b.run.worktree,"testFile"=>c.file.json(),"runId"=>&b.run.run_id,"revision"=>b.revision,"reason"=>summary,"at"=>b.at,"notRun"=>not_run.clone()});
        }
    }
    if removed || rows.len() != before {
        put(tx, key, Value::Array(rows))?;
    }
    Ok(())
}
