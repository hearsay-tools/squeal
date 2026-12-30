//! 032-767: the reason of a test that never gets a result comes and goes with
//! the list that says so, also when it never ran.
use super::*;
use rusqlite::Connection;

fn db(rows: Value) -> Connection {
    let db = Connection::open_in_memory().unwrap();
    db.execute_batch("CREATE TABLE meta(key TEXT PRIMARY KEY,value TEXT)")
        .unwrap();
    let sql = "INSERT INTO meta VALUES('unknown-files:w',?)";
    db.execute(sql, [squeal_json::to_string(&rows)]).unwrap();
    db
}
fn row(path: &str, key: Option<&str>, reason: &str, ran: bool) -> Value {
    object! {
        "testFile"=>TestFileRef::new("p", path).json(),"key"=>key,"reason"=>reason,"ran"=>ran,
        "samples"=>array![],"notRun"=>Value::Null,"revision"=>1,"at"=>2
    }
}
/// The path, reason and `ran` of each entry after a list of these files.
fn after(db: &mut Connection, files: &[(&str, bool, Option<&str>)]) -> Vec<(String, String, bool)> {
    let tx = db.transaction().unwrap();
    let names: Vec<_> = (files.iter()).map(|f| TestFileRef::new("p", f.0)).collect();
    let rows = names.iter().zip(files).map(|(n, f)| (n, f.1, f.2));
    listed(&tx, "w", (3, 4), None, rows).unwrap();
    tx.commit().unwrap();
    let raw: String = db
        .query_row("SELECT value FROM meta", [], |r| r.get(0))
        .unwrap();
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let rows = squeal_json::parse(&raw).unwrap();
    let rows = rows.as_array().unwrap().iter();
    rows.map(|v| {
        let ran = v["ran"].as_bool().unwrap();
        (text(&v["testFile"]["path"]), text(&v["reason"]), ran)
    })
    .collect()
}
fn entry(path: &str, reason: &str, ran: bool) -> (String, String, bool) {
    (path.into(), reason.into(), ran)
}

#[test]
fn a_list_brings_the_reason_and_takes_it_away() {
    let crashed = row("k.js", Some("K"), "run crashed", false);
    let mut db = db(array![crashed, row("ran.js", None, "sub", true)]);
    let kept = entry("k.js", "run crashed", false);
    let never = [
        ("k.js", true, None),
        ("ran.js", false, Some("sub")),
        ("x.js", false, Some("sub")),
    ];
    let all = [
        kept.clone(),
        entry("ran.js", "sub", true),
        entry("x.js", "sub", false),
    ];
    assert_eq!(after(&mut db, &never), all);
    assert_eq!(after(&mut db, &never), all);
    // A first part of a list says nothing of the others.
    assert_eq!(after(&mut db, &[("k.js", true, None)]), all);
    let moved = [("ran.js", true, None), ("x.js", false, Some("other"))];
    let left = [kept, entry("x.js", "other", false)];
    assert_eq!(after(&mut db, &moved), left);
}

#[test]
fn many_entries_have_a_bound_and_do_not_move() {
    let mut db = db(array![]);
    let names: Vec<_> = (0..NEVER + 5).map(|n| format!("{n:05}.js")).collect();
    let files: Vec<_> = (names.iter())
        .map(|n| (n.as_str(), false, Some("sub")))
        .collect();
    let first = after(&mut db, &files);
    assert_eq!(first.len(), NEVER);
    assert_eq!(after(&mut db, &files), first);
}
