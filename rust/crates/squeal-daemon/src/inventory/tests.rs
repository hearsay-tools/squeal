use super::*;
use rusqlite::Connection;
use squeal_engine::keying::GlobListings;
use squeal_json::{array, object};

fn database() -> Connection {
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
        ("observed.app.ui", r#"{"test":["../bad"]}"#),
        ("observed.app.ui", r#"{"test":["/"]}"#),
        ("observedStartup.app.ui", "{}"),
        ("observedDirect.app.ui", r#"{"test":["dir/"]}"#),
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
