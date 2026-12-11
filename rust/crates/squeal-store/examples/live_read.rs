//! A manual live-store read (spec 032 D7, D8): `cargo run --example live_read [<path>]` finds the
//! worktree holding `<path>` (default: the current directory), its common dir and ids, and reads
//! its rows from `store.sqlite` and `code.sqlite` read-only, one short transaction each, on
//! indexed lookups only. It prints the result as JSON with each read's time. Never a CI gate.

use std::path::PathBuf;
use std::time::Instant;

use squeal_json::{Object, Value};
use squeal_store::layout::{
    StorePaths, clone_id_of, find_worktree_root, resolve_common_dir, worktree_id_for,
};
use squeal_store::{Snapshot, StoreError, StoreKind, Stored, read};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let start = match std::env::args().nth(1) {
        Some(path) => PathBuf::from(path),
        None => std::env::current_dir()?,
    };
    let root = find_worktree_root(&start).ok_or("not inside a git worktree")?;
    let common = resolve_common_dir(&root)?.ok_or("no usable .git entry")?;
    let id = worktree_id_for(&root)?;
    let paths = StorePaths::of(&common);
    let mut out = Object::new();
    out.insert("root", root.to_string_lossy().into_owned());
    out.insert("commonDir", common.to_string_lossy().into_owned());
    out.insert("worktreeId", id.as_str());
    out.insert("cloneId", clone_id_of(&common.to_string_lossy()));

    let started = Instant::now();
    let main = read(paths.path(StoreKind::Main), StoreKind::Main, |s| {
        main_store(s, &id)
    })?;
    out.insert("store", timed(main, started));

    let started = Instant::now();
    let code = read(paths.path(StoreKind::Code), StoreKind::Code, |s| {
        code_store(s, &id)
    })?;
    out.insert("code", timed(code, started));

    println!("{}", squeal_json::to_string_pretty(&Value::Object(out)));
    Ok(())
}

fn timed(mut object: Object, started: Instant) -> Object {
    let ms = started.elapsed().as_secs_f64() * 1000.0;
    object.insert("readMs", (ms * 100.0).round() / 100.0);
    object
}

fn main_store(s: &Snapshot<'_>, id: &str) -> Result<Object, StoreError> {
    let mut out = Object::new();
    let columns = ["root", "is_main", "daemon_version", "daemon_heartbeat_at"];
    let worktree = s.select("worktrees", &columns, "WHERE id = ?1", [id])?;
    out.insert(
        "worktree",
        worktree.first().map(row_json).unwrap_or(Value::Null),
    );
    let revision: Option<i64> = s
        .connection()
        .query_row(
            "SELECT max(number) FROM revisions WHERE worktree_id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| s.error(e))?;
    out.insert("revision", revision);
    let states = s.select(
        "known_states",
        &["outcome"],
        "WHERE worktree_id = ?1 ORDER BY check_id",
        [id],
    )?;
    let mut outcomes = Object::new();
    for row in &states {
        let outcome = row
            .get("outcome")
            .and_then(Stored::as_text)
            .unwrap_or("?")
            .to_owned();
        let count = match outcomes.get(&outcome) {
            Some(Value::Int(n)) => n + 1,
            _ => 1,
        };
        outcomes.insert(outcome, count);
    }
    out.insert("knownStates", outcomes);
    out.insert("statesMarker", s.meta(&format!("states-marker.{id}"))?);
    Ok(out)
}

fn code_store(s: &Snapshot<'_>, id: &str) -> Result<Object, StoreError> {
    let mut out = Object::new();
    let count: i64 = s
        .connection()
        .query_row(
            "SELECT count(*) FROM states WHERE worktree_id = ?1",
            [id],
            |r| r.get(0),
        )
        .map_err(|e| s.error(e))?;
    out.insert("states", count);
    out.insert("coverageParts", s.has_table("coverage_parts")?);
    Ok(out)
}

fn row_json(row: &squeal_store::Row) -> Value {
    let object: Object = row
        .iter()
        .map(|(column, value)| {
            let json = match value {
                Stored::Null => Value::Null,
                Stored::Integer(n) => Value::Int(*n),
                Stored::Real(x) => Value::Real(*x),
                Stored::Text(t) => Value::from(t.as_str()),
                Stored::Blob(b) => Value::from(format!("<{} bytes>", b.len())),
            };
            (column, json)
        })
        .collect();
    Value::Object(object)
}
