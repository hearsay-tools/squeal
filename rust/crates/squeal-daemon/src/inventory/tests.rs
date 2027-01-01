use super::*;
use rusqlite::Connection;
use squeal_engine::keying::GlobListings;
use squeal_json::{Value, array, object};

fn database() -> Connection {
    forget();
    let db = Connection::open_in_memory().unwrap();
    let sql = include_str!("../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
        .unwrap();
    db
}

fn delta(name: &str) -> Delta {
    let report = object! {
        "observed" => array![object! {
            "testFile" => object! { "project" => "app.ui", "path" => "a.js" },
            "paths" => array![name], "directories" => array!["",name],
            "direct" => array![name], "modules" => array![name],
            "recursive" => array![name], "rewritten" => array!["generated"]
        }],
        "environmentObserved" => array![object! {"project" => "app.ui", "paths" => array![name]}]
    };
    Delta::new(
        Some(&report),
        vec![GlobListings {
            project: "app.ui".into(),
            module: "m.js".into(),
            listings: vec!["./".into(), format!("{name}/")],
        }],
    )
    .unwrap()
}

#[test]
fn rollback_peer_commit_retry_merges_both_deltas_once() {
    let mut db = database();
    let a = delta("😀");
    let b = delta("\u{e000}");
    let tx = db.transaction().unwrap();
    assert_eq!(
        a.merge(&tx).unwrap(),
        Growth {
            before: 0,
            after: 1
        }
    );
    tx.rollback().unwrap();
    let tx = db.transaction().unwrap();
    assert_eq!(load(&tx).unwrap().stamp, 0);
    assert_eq!(
        b.merge(&tx).unwrap(),
        Growth {
            before: 0,
            after: 1
        }
    );
    tx.commit().unwrap();
    let tx = db.transaction().unwrap();
    assert_eq!(
        a.merge(&tx).unwrap(),
        Growth {
            before: 1,
            after: 2
        }
    );
    tx.commit().unwrap();
    let tx = db.transaction().unwrap();
    assert_eq!(
        b.merge(&tx).unwrap(),
        Growth {
            before: 2,
            after: 2
        }
    );
    assert_eq!(
        a.merge(&tx).unwrap(),
        Growth {
            before: 2,
            after: 2
        }
    );
    let merged = load(&tx).unwrap();
    assert_eq!(merged.stamp, 2);
    assert_eq!(merged.globs[0].listings, ["./", "😀/", "\u{e000}/"]);
    let report = merged.observed.unwrap();
    let row = &report["observed"][0];
    assert_eq!(row["testFile"]["project"], "app.ui");
    assert_eq!(row["paths"], array!["generated", "😀", "\u{e000}"]);
    assert_eq!(row["directories"], array!["", "😀", "\u{e000}"]);
    for key in ["direct", "modules", "recursive"] {
        assert_eq!(row[key], array!["😀", "\u{e000}"]);
    }
    assert_eq!(
        report["environmentObserved"][0]["paths"],
        array!["😀", "\u{e000}"]
    );
}

#[test]
fn malformed_rows_are_never_an_empty_seed_or_silently_overwritten() {
    let mut db = database();
    for (key, raw) in [
        ("observed.app.ui", "not json"),
        ("observed.app.ui", r#"{"test":[1]}"#),
        ("observedStartup.app.ui", "{}"),
        ("observedModules.app.ui", r#"{"test":["\ud800"]}"#),
        ("globListings.app.ui", r#"{"m":["missing suffix"]}"#),
        ("dev.inventory.growth", "-1"),
    ] {
        let tx = db.transaction().unwrap();
        tx.execute("INSERT INTO meta(key,value) VALUES (?,?)", [key, raw])
            .unwrap();
        assert!(load(&tx).is_err(), "{key} {raw}");
        assert!(delta("good").merge(&tx).is_err(), "{key} {raw}");
        tx.rollback().unwrap();
    }
}

/// 032-1360: a global setup that reads a file outside the worktree. Beta.266 and
/// before stop at such a name in the list of the startup files.
#[test]
fn a_startup_file_outside_the_worktree_is_kept_in_a_list_of_its_own() {
    let mut db = database();
    let report = |paths: Value| {
        let row = object! {"project" => "app.ui", "paths" => paths};
        Some(object! {"environmentObserved" => array![row]})
    };
    let delta = |paths| Delta::new(report(paths).as_ref(), vec![]).unwrap();
    let tx = db.transaction().unwrap();
    for (paths, after) in [
        (array!["/out/b", "setup.mjs"], 1),
        (array!["../a", "/out/b"], 2),
        (array!["../a", "setup.mjs"], 2),
    ] {
        assert_eq!(delta(paths).merge(&tx).unwrap().after, after);
    }
    let kept = |key| tx.query_row("SELECT value FROM meta WHERE key=?", [key], |r| r.get(0));
    let startup: String = kept("observedStartup.app.ui").unwrap();
    assert_eq!(startup, r#"["setup.mjs"]"#);
    let outside: String = kept("dev.inventory.outside.app.ui").unwrap();
    assert_eq!(outside, r#"["../a","/out/b"]"#);
    let report = load(&tx).unwrap().observed.unwrap();
    let paths = report["environmentObserved"][0]["paths"]
        .as_array()
        .unwrap();
    let mut paths: Vec<_> = paths.iter().map(|p| p.as_str().unwrap()).collect();
    paths.sort_unstable();
    assert_eq!(paths, ["../a", "/out/b", "setup.mjs"]);
    assert_eq!(report["environmentObserved"].as_array().unwrap().len(), 1);
}

#[test]
fn a_read_with_an_unusable_name_fails_neither_a_load_nor_a_merge() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    for (key, raw) in [
        (
            "observed.app.ui",
            r#"{"../t":["x"],"test":["","../bad","/","/a/","C:\\x","in/","./"]}"#,
        ),
        ("observedDirect.app.ui", r#"{"test":["dir/"]}"#),
        ("observedModules.app.ui", r#"{"test":["../bad"]}"#),
    ] {
        tx.execute("INSERT INTO meta(key,value) VALUES (?,?)", [key, raw])
            .unwrap();
    }
    delta("good").merge(&tx).unwrap();
    let report = load(&tx).unwrap().observed.unwrap();
    let rows = report["observed"].as_array().unwrap();
    let row = rows.iter().find(|r| r["testFile"]["path"] == "test");
    // "/" is not the root of the worktree.
    let row = row.unwrap();
    assert_eq!(row["directories"], array!["", "in"]);
    assert_eq!(row["paths"], array!["", "../bad", "/", "/a/", "C:\\x"]);
    let mut keying = squeal_engine::keying::Keying::default();
    let mut ledger = squeal_engine::revision::Ledger::default();
    keying.learn(&mut ledger, &report).unwrap();
}

#[test]
fn marker_moves_on_globs_or_marks_alone_and_not_on_an_empty_inventory() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    assert_eq!(Delta::default().merge(&tx).unwrap().after, 0);
    let glob = Delta::new(
        None,
        vec![GlobListings {
            project: "".into(),
            module: "m".into(),
            listings: vec!["./".into(), "deep/".into()],
        }],
    )
    .unwrap();
    assert_eq!(glob.merge(&tx).unwrap().after, 1);
    assert!(load(&tx).unwrap().observed.is_none());
    let report = object! { "observed"=>array![object! {
        "testFile"=>object! {"project"=>"", "path"=>"t"},
        "paths"=>array![], "directories"=>array![], "modules"=>array!["dep"]
    }]};
    let marks = Delta::new(Some(&report), vec![]).unwrap();
    assert_eq!(marks.merge(&tx).unwrap().after, 2);
    assert_eq!(marks.merge(&tx).unwrap().after, 2);
    assert_eq!(glob.merge(&tx).unwrap().after, 2);
    let shared = load(&tx).unwrap();
    assert_eq!(
        shared.observed.unwrap()["observed"][0]["modules"],
        array!["dep"]
    );
    assert_eq!(shared.globs[0].project, "");
    assert_eq!(
        tx.query_row(
            "SELECT value FROM meta WHERE key='globListings.'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        r#"{"m":["./","deep/"]}"#
    );
}
mod walks;

#[test]
fn frozen_shared_rows_round_trip_and_a_stale_noop_reports_peer_growth() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let frozen = include_str!("../../../../../test/contracts/store/rows.jsonl");
    let mut seed = tx
        .prepare("INSERT INTO meta(key,value) VALUES (?,?)")
        .unwrap();
    for line in frozen.lines() {
        let entry = squeal_json::parse(line).unwrap();
        if entry["table"] == "meta" {
            let row = &entry["row"];
            let Some(key) = row["key"]["text"].as_str() else {
                continue;
            };
            if sets::Family::identify(key).is_some() {
                seed.execute([key, row["value"]["text"].as_str().unwrap()])
                    .unwrap();
            }
        }
    }
    drop(seed);
    let initial = load(&tx).unwrap();
    assert_eq!(
        initial.globs[0].listings,
        ["src/data/", "src/deep/", "src/deep/z/"]
    );
    let observed = &initial.observed.as_ref().unwrap()["observed"][0];
    assert_eq!(observed["directories"], array!["src"]);
    assert_eq!(observed["direct"], array!["src/a.ts", "src/b.ts"]);
    assert_eq!(
        observed["modules"],
        array!["@scope/pkg", "node:fs", "vitest"]
    );
    let stale = Delta::new(initial.observed.as_ref(), initial.globs).unwrap();
    tx.commit().unwrap();

    let tx = db.transaction().unwrap();
    let extra = ["\u{e000}", "😀"].map(|module| GlobListings {
        project: "".into(),
        module: module.into(),
        listings: vec!["./".into()],
    });
    Delta::new(None, extra.into()).unwrap().merge(&tx).unwrap();
    tx.commit().unwrap();

    let tx = db.transaction().unwrap();
    let change = stale.merge(&tx).unwrap();
    assert_ne!(initial.stamp, change.before);
    assert_eq!(change.before, change.after);
    let merged = load(&tx).unwrap();
    assert_eq!(merged.observed, initial.observed);
    let names: Vec<_> = merged.globs.iter().map(|g| g.module.as_str()).collect();
    assert_eq!(names, ["src/b.ts", "😀", "\u{e000}"]);
}

mod forgotten;
mod mirror;
mod partial;
mod parts;
mod scale;
mod splice;

// Run alone with cargo test --release -p squeal-daemon --lib inventory::tests::size_l -- --ignored --nocapture
#[cfg(not(debug_assertions))]
#[test]
#[ignore = "writer latency requires an isolated release build"]
fn size_l() {
    let longest = scale::exercise(2000);
    assert!(
        longest < std::time::Duration::from_millis(150),
        "longest inventory hold: {longest:?}"
    );
}

#[test]
fn inventory_replay_is_quiet_and_exact() {
    scale::exercise(16);
}
mod replay;
