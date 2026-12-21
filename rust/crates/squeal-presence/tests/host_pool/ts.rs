//! Rust and TypeScript 0.1.812 in one pool, each way: permits exclude each other, holder rows
//! read the same, a killed holder of either frees its permit at once, and marks are the same
//! bytes and parse the same. Needs `SQUEAL_NODE` (Node 22.19 or later) and the repository's
//! `src/` tree; ignored otherwise (see the crate's `host_pool.rs`).

use squeal_json::{Object, Value};
use squeal_presence::host::pool::{PoolMark, mark_file, permit_file, read_marks, write_mark};
use squeal_presence::host::read_record;

use crate::common::{Child, TempDir, hold_elsewhere, owner, wall_ms};
use crate::mark::{bare, exec, full, js, runner_host};

fn ts_hold(path: &std::path::Path, worktree: &str) -> Child {
    let mut child = Child::ts(&["hold", &path.to_string_lossy(), worktree]);
    assert_eq!(child.line(), "held");
    child
}

fn ts_once(args: &[&str]) -> String {
    let mut child = Child::ts(args);
    let line = child.line();
    child.finish();
    line
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn ts_and_rust_permits_exclude_each_other() {
    let base = TempDir::new("ts-permits");
    let pool = base.pool();
    let first = pool.path().join(permit_file(0));
    let before = wall_ms();
    let ts = ts_hold(&first, "ts-wt");
    let after = wall_ms();
    let record = read_record(&first);
    assert_eq!(record["kind"], "holder");
    assert_eq!(record["pid"], i64::from(ts.pid()));
    assert_eq!(record["worktreeId"], "ts-wt");
    let since = record["since"].as_i64().unwrap();
    assert!((before..=after).contains(&since), "TypeScript's wall clock");
    assert!(pool.take(0, &owner("rs-wt"), &wall_ms).unwrap().is_none());
    let rest = pool.take_up_to(3, 2, &owner("rs-wt"), &wall_ms).unwrap();
    assert_eq!(rest.iter().map(|p| p.index()).collect::<Vec<_>>(), [1, 2]);
    // TypeScript finds Rust's permits held and reads Rust's holder row exactly.
    let second = pool.path().join(permit_file(1));
    assert_eq!(ts_once(&["take", &second.to_string_lossy(), "x"]), "busy");
    drop(rest);
    ts.finish();

    let held = pool.take(0, &owner("rs-wt"), &|| 1234).unwrap().unwrap();
    assert_eq!(ts_once(&["take", &first.to_string_lossy(), "x"]), "busy");
    assert_eq!(
        ts_once(&["record", &first.to_string_lossy()]),
        format!(
            "{{\"pid\":{},\"worktreeId\":\"rs-wt\",\"since\":1234}}",
            std::process::id()
        )
    );
    held.release();
    assert_eq!(ts_once(&["take", &first.to_string_lossy(), "x"]), "took");
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn a_killed_holder_of_either_frees_its_permit_at_once() {
    let base = TempDir::new("ts-kill");
    let pool = base.pool();
    let path = pool.path().join(permit_file(0));
    let ts = ts_hold(&path, "ts-wt");
    assert!(pool.take(0, &owner("rs"), &wall_ms).unwrap().is_none());
    ts.kill();
    let taken = pool.take(0, &owner("rs"), &wall_ms).unwrap();
    assert!(taken.is_some(), "TypeScript's SIGKILLed permit");
    drop(taken);

    let rust = hold_elsewhere(&path, "rs-child");
    assert_eq!(ts_once(&["take", &path.to_string_lossy(), "ts"]), "busy");
    rust.kill();
    assert_eq!(ts_once(&["take", &path.to_string_lossy(), "ts"]), "took");
}

/// A mark as TypeScript's `PoolMark` object, the input of `writeMark`.
fn ts_input(mark: &PoolMark) -> String {
    let mut o = Object::new();
    o.insert("id", &mark.id);
    o.insert("want", mark.want as f64);
    o.insert("grant", mark.grant as f64);
    o.insert("since", mark.since.map_or(Value::Null, Value::from));
    if let Some(p) = &mark.project {
        o.insert(
            "project",
            squeal_json::object! { "id" => &p.id, "slots" => p.slots as f64 },
        );
    }
    if mark.slow {
        o.insert("slow", true);
    }
    if let Some(least) = mark.least {
        o.insert("least", least as f64);
    }
    if let Some(cores) = mark.cores {
        o.insert("cores", cores);
    }
    if let Some(background) = mark.background {
        o.insert("background", background as f64);
    }
    if let Some(e) = &mark.exec {
        o.insert(
            "exec",
            squeal_json::object! {
                "pid" => e.pid as f64,
                "permitIndex" => e.permit_index.map_or(Value::Null, |i| Value::from(i as f64)),
                "worktreeId" => &e.worktree_id,
                "command" => &e.command,
            },
        );
    }
    squeal_json::to_string(&Value::Object(o))
}

/// The marks of the fixtures as TypeScript's `readMarks` returns them, in `parseMark`'s order.
fn ts_output(mark: &PoolMark) -> Value {
    let mut o = Object::new();
    o.insert("id", &mark.id);
    o.insert("want", mark.want as f64);
    o.insert("grant", mark.grant as f64);
    o.insert("since", mark.since.map_or(Value::Null, Value::from));
    if mark.slow {
        o.insert("slow", true);
    }
    if let Some(least) = mark.least {
        o.insert("least", least as f64);
    }
    if let Some(cores) = mark.cores {
        o.insert("cores", cores);
    }
    if let Some(background) = mark.background {
        o.insert("background", background as f64);
    }
    if let Some(e) = &mark.exec {
        o.insert(
            "exec",
            squeal_json::object! {
                "pid" => e.pid as f64,
                "permitIndex" => e.permit_index.map_or(Value::Null, |i| Value::from(i as f64)),
                "worktreeId" => &e.worktree_id,
                "command" => &e.command,
            },
        );
    }
    if let Some(p) = &mark.project {
        o.insert(
            "project",
            squeal_json::object! { "id" => &p.id, "slots" => p.slots as f64 },
        );
    }
    Value::Object(o)
}

#[test]
#[ignore = "needs SQUEAL_NODE and the TypeScript tree"]
fn marks_are_the_same_bytes_and_read_the_same_each_way() {
    let fixtures = [full(), exec(), runner_host(), bare("waiting-none")];
    let ts_base = TempDir::new("ts-marks-ts");
    let rs_base = TempDir::new("ts-marks-rs");
    let (ts_pool, rs_pool) = (ts_base.pool(), rs_base.pool());
    for mark in &fixtures {
        let dir = ts_pool.path().to_string_lossy();
        assert_eq!(ts_once(&["write", &dir, &ts_input(mark)]), "written");
        write_mark(rs_pool.path(), mark).unwrap();
        let name = mark_file(&mark.id);
        let ts_bytes = std::fs::read(ts_pool.path().join(&name)).unwrap();
        let rs_bytes = std::fs::read(rs_pool.path().join(&name)).unwrap();
        assert_eq!(
            String::from_utf8(rs_bytes).unwrap(),
            String::from_utf8(ts_bytes).unwrap(),
            "{name}"
        );
    }
    let now = wall_ms().to_string();
    // TypeScript reads Rust's marks as Rust parses them; Rust reads TypeScript's.
    let rs_dir = rs_pool.path().to_string_lossy();
    let ts_read = squeal_json::parse(&ts_once(&["read", &rs_dir, "reader", &now])).unwrap();
    let mut ts_read: Vec<String> = ts_read
        .as_array()
        .unwrap()
        .iter()
        .map(squeal_json::to_string)
        .collect();
    let mut rs_read = read_marks(ts_pool.path(), &[&js("reader")], wall_ms() as f64).unwrap();
    let mut expected: Vec<String> = rs_read
        .iter()
        .map(|m| squeal_json::to_string(&ts_output(m)))
        .collect();
    ts_read.sort();
    expected.sort();
    assert_eq!(ts_read, expected);
    rs_read.sort_by_key(|m| m.id.to_string_lossy().into_owned());
    let mut parsed: Vec<PoolMark> = fixtures
        .iter()
        .map(|m| PoolMark::parse(&m.body()).unwrap())
        .collect();
    parsed.sort_by_key(|m| m.id.to_string_lossy().into_owned());
    assert_eq!(rs_read, parsed);

    // Both leave out the reader's own mark.
    let own = full().id.to_string_lossy().into_owned();
    let ts_own = squeal_json::parse(&ts_once(&["read", &rs_dir, &own, &now])).unwrap();
    assert_eq!(ts_own.as_array().unwrap().len(), fixtures.len() - 1);
    let rs_own = read_marks(ts_pool.path(), &[&full().id], wall_ms() as f64).unwrap();
    assert_eq!(rs_own.len(), fixtures.len() - 1);
}
