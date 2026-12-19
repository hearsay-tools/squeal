//! Descriptor comparison for an imported pass (D10 and D27). This is not
//! the runner part comparison: installed dependencies and setup files count.
use super::*;
use squeal_keys::environment::config_field_hash;

pub(super) fn put(db: &Connection, bundle: &Value, now: i64) -> Result<()> {
    for e in items(&bundle["environments"]) {
        if !e["descriptor"].is_null() {
            db.execute(
                "INSERT INTO environments(hash,descriptor,recorded_at) VALUES(?,?,?)
              ON CONFLICT(hash) DO UPDATE SET descriptor=excluded.descriptor,recorded_at=excluded.recorded_at
              WHERE json_type(environments.descriptor,'$.browser') IS NULL
                AND json_type(excluded.descriptor,'$.browser') IS NOT NULL",
                params![text(&e["hash"]),to_string(&e["descriptor"]),now],
            )?;
        }
    }
    Ok(())
}
const FIELDS: [&str; 8] = [
    "project",
    "runnerName",
    "runnerVersion",
    "adapterVersion",
    "nodeVersion",
    "platform",
    "arch",
    "installedDependencies",
];
fn sound(d: &Value) -> bool {
    number(&d["keyFormat"]).is_some()
        && FIELDS.iter().all(|k| d[*k].as_str().is_some())
        && d["env"]["names"].as_array().is_some()
        && d["env"]["hash"].as_str().is_some()
        && d["config"].as_object().is_some()
        && d["files"].as_array().is_some()
        && d["ci"].as_bool().is_some()
}
pub(super) fn local(db: &Connection, worktree: &str) -> Result<Vec<Value>> {
    if !db.table_exists(None, "worktree_environment_hashes")? {
        return Ok(vec![]);
    }
    let mut q = db.prepare(if db.table_exists(None,"environments")? {
        "SELECT w.project,w.hash,e.descriptor FROM worktree_environment_hashes w
        LEFT JOIN environments e ON e.hash=w.hash WHERE w.worktree_id=? ORDER BY w.project" } else {"SELECT project,hash,NULL FROM worktree_environment_hashes WHERE worktree_id=? ORDER BY project"})?;
    let rows = q.query_map([worktree], |r| {
        let project: String = r.get(0)?;
        let hash: String = r.get(1)?;
        let raw: Option<String> = r.get(2)?;
        let descriptor = raw.and_then(|s| parse(&s).ok()).filter(sound);
        Ok(object! {"project"=>project,"hash"=>hash,"descriptor"=>descriptor})
    })?;
    Ok(rows.collect::<rusqlite::Result<_>>()?)
}
fn files(d: &Value) -> HashMap<&str, &Value> {
    items(&d["files"])
        .iter()
        .map(|f| (text(&f[0]), &f[1]))
        .collect()
}
fn equal(a: &Value, b: &Value) -> bool {
    if !sound(a)
        || !sound(b)
        || a["keyFormat"] != b["keyFormat"]
        || FIELDS.iter().any(|k| a[*k] != b[*k])
        || a["env"]["hash"] != b["env"]["hash"]
        || files(a) != files(b)
    {
        return false;
    }
    let tolerated = |field: &str| match (text(&a["runnerName"]), field) {
        ("vitest", "watch" | "coverage") | ("node-test", "coverage") => true,
        ("vitest", "browser") => {
            a["browser"].as_bool() == Some(false) && b["browser"].as_bool() == Some(false)
        }
        ("vitest", "allowOnly") => {
            a["config"][field] == config_field_hash(&false.into()).as_str()
                && b["config"][field] == config_field_hash(&true.into()).as_str()
        }
        _ => false,
    };
    entries(&a["config"])
        .chain(entries(&b["config"]))
        .all(|(k, _)| tolerated(k) || a["config"].get(k) == b["config"].get(k))
}
pub(super) fn compatible(export: &Value, here: &Value) -> bool {
    export["hash"] == here["hash"] || equal(&export["descriptor"], &here["descriptor"])
}
