//! 032-525: a growth takes the keys it can reach from the other worktrees, in
//! its own transaction and with no daemon there, and no key besides.
use super::*;
use rusqlite::{Connection, params};
use squeal_engine::keying::GlobListings;
use squeal_json::{Value, array, object};

/// (worktree, project, path). `a.js` is in two projects.
const ROWS: [(&str, &str, &str); 7] = [
    ("w", "app", "a.js"),
    ("w", "app", "b.js"),
    ("w", "app", "c.js"),
    ("w", "lib", "a.js"),
    ("peer", "app", "a.js"),
    ("peer", "app", "b.js"),
    ("peer", "lib", "a.js"),
];

fn database() -> Connection {
    let db = Connection::open_in_memory().unwrap();
    let sql = include_str!("../../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
        .unwrap();
    for (wt, project, path) in ROWS {
        db.execute(
            "INSERT INTO main.test_file_keys VALUES (?,?,?,'k',1,NULL)",
            [wt, project, path],
        )
        .unwrap();
        db.execute(
            "INSERT OR IGNORE INTO worktree_environment_hashes VALUES (?,?,'h',0)",
            [wt, project],
        )
        .unwrap();
        db.execute(
            "INSERT OR IGNORE INTO checks VALUES (NULL,'test',?,?,'t',NULL,NULL,NULL,0,1)",
            [project, path],
        )
        .unwrap();
        db.execute(
            "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
             VALUES (?,(SELECT id FROM checks WHERE project=? AND test_path=?),'pass','current')",
            [wt, project, path],
        )
        .unwrap();
    }
    db
}

fn reads(project: &str, path: &str, read: &str) -> Value {
    object! {
        "testFile" => object! { "project" => project, "path" => path },
        "paths" => array![read], "directories" => array![]
    }
}

fn publish(db: &mut Connection, by: &str, report: Value, inventory_at: Option<u64>) -> Growth {
    let delta = Delta::new(Some(&report), vec![]).unwrap();
    let tx = db.transaction().unwrap();
    let mut late = inventory_at.map(|stamp| Publication {
        stamp,
        history: None,
        missed: Some(vec![]),
    });
    let (growth, ..) = super::publish(&tx, by, &delta, late.as_mut()).unwrap();
    tx.commit().unwrap();
    growth
}

/// The writer keeps its trust in the other worktrees, and what hooks read of
/// them, except for what a growth says that it took (032-1031).
#[test]
fn a_growth_tells_each_worktree_and_file_that_it_took() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let rows = array![reads("app", "a.js", "x"), reads("lib", "a.js", "x")];
    let delta = Delta::new(Some(&object! {"observed" => rows}), vec![]).unwrap();
    let (_, mut taken, _) = super::publish(&tx, "w", &delta, None).unwrap();
    taken.sort_by_key(|(_, files)| files.as_ref().map(|f| f[0].project.clone()));
    let file = |project| Some(vec![TestFileRef::new(project, "a.js")]);
    assert_eq!(
        taken,
        [("peer".into(), file("app")), ("peer".into(), file("lib"))]
    );
    // The same again adds nothing.
    let (_, taken, _) = super::publish(&tx, "w", &delta, None).unwrap();
    assert_eq!(taken, []);
}

/// The rows of `wt` without a key. No other row may have lost its pass.
fn withheld(db: &Connection, wt: &str) -> Vec<String> {
    let rows = |sql: &str| -> Vec<String> {
        let mut q = db.prepare(sql).unwrap();
        let rows = q.query_map(params![wt], |r| r.get(0)).unwrap();
        rows.map(Result::unwrap).collect()
    };
    let keys = rows(
        "SELECT project||':'||path FROM test_file_keys
         WHERE worktree_id=? AND key IS NULL ORDER BY 1",
    );
    let stale = rows(
        "SELECT c.project||':'||c.test_path FROM known_states s JOIN checks c ON c.id=s.check_id
         WHERE s.worktree_id=? AND s.validity<>'current' ORDER BY 1",
    );
    assert_eq!(keys, stale);
    keys
}

fn told(db: &mut Connection, applied: u64) -> Option<Vec<TestFileRef>> {
    withdrawn_since(&db.transaction().unwrap(), "w", applied).unwrap()
}

#[test]
fn reads_of_a_file_take_only_its_key() {
    let mut db = database();
    let report = |read| object! {"observed" => array![reads("app", "a.js", read)]};
    let growth = publish(&mut db, "peer", report("x"), None);
    // The same path in another project is another file.
    assert_eq!(withheld(&db, "w"), ["app:a.js"]);
    assert!(withheld(&db, "peer").is_empty());
    assert_eq!(
        told(&mut db, growth.before),
        Some(vec![TestFileRef::new("app", "a.js")])
    );
    assert_eq!(told(&mut db, growth.after), None);
    // Nothing new, or a file that this worktree does not list.
    for (path, read) in [("a.js", "x"), ("only-there.js", "y")] {
        let applied = growth.after;
        let row = reads("app", path, read);
        publish(&mut db, "peer", object! {"observed" => array![row]}, None);
        assert_eq!(withheld(&db, "w"), ["app:a.js"]);
        assert_eq!(told(&mut db, applied), None);
    }
}

#[test]
fn a_directory_read_counts_like_a_file_read() {
    for field in ["directories", "rewritten"] {
        let mut db = database();
        publish(&mut db, "peer", only(field, "d"), None);
        assert_eq!(withheld(&db, "w"), ["app:b.js"], "{field}");
    }
}

/// A row of `b.js` with one name in one field.
fn only(field: &str, name: &str) -> Value {
    let row = object! {
        "testFile" => object! { "project" => "app", "path" => "b.js" }, field => array![name]
    };
    object! {"observed" => array![row]}
}

/// That a run loaded the file says what kind of input a read is. Of a file
/// that only a walk names it is in the record, and takes no key (032-1347).
#[test]
fn a_mark_takes_a_key_only_where_a_run_read_the_file() {
    for field in ["direct", "modules"] {
        let mut db = database();
        let grown = publish(&mut db, "peer", only(field, "d"), None);
        assert_eq!(grown.after, grown.before + 1, "others have to hear of it");
        assert!(withheld(&db, "w").is_empty(), "{field}");
        assert_eq!(told(&mut db, grown.before), None);
        // The read comes later, or both at once, or the mark comes later.
        publish(&mut db, "peer", only("rewritten", "d"), None);
        assert_eq!(withheld(&db, "w"), ["app:b.js"], "{field}");

        let mut db = database();
        let row = object! {
            "testFile" => object! { "project" => "app", "path" => "b.js" },
            "paths" => array!["d"], field => array!["d"]
        };
        publish(&mut db, "peer", object! {"observed" => array![row]}, None);
        assert_eq!(withheld(&db, "w"), ["app:b.js"], "{field}");

        let mut db = database();
        let tx = db.transaction().unwrap();
        let read = Delta::new(Some(&only("rewritten", "d")), vec![]).unwrap();
        read.merge(&tx).unwrap();
        tx.commit().unwrap();
        publish(&mut db, "peer", only(field, "d"), None);
        assert_eq!(withheld(&db, "w"), ["app:b.js"], "{field}");
    }
}

#[test]
fn a_shared_input_takes_the_whole_project_whatever_came_with_it() {
    let glob = || GlobListings {
        project: "app".into(),
        module: "m.js".into(),
        listings: vec!["./".into()],
    };
    let startup = array![object! {"project" => "app", "paths" => array!["setup.js"]}];
    let file = array![reads("app", "a.js", "x")];
    let with_startup = object! {"observed" => file.clone(), "environmentObserved" => startup};
    let with_glob = object! {"observed" => file};
    // The families of one delta have no fixed order. Repeat for both.
    for _ in 0..16 {
        for (report, globs) in [(&with_startup, vec![]), (&with_glob, vec![glob()])] {
            let mut db = database();
            let delta = Delta::new(Some(report), globs).unwrap();
            let tx = db.transaction().unwrap();
            let (_, taken, _) = super::publish(&tx, "peer", &delta, None).unwrap();
            assert_eq!(taken, [("w".into(), None)]);
            tx.commit().unwrap();
            assert_eq!(withheld(&db, "w"), ["app:a.js", "app:b.js", "app:c.js"]);
        }
    }
}

#[test]
fn a_late_inventory_is_withheld_after_every_growth_it_missed() {
    let mut db = database();
    for path in ["a.js", "b.js"] {
        let row = reads("app", path, "x");
        publish(&mut db, "peer", object! {"observed" => array![row]}, None);
    }
    assert_eq!(withheld(&db, "w"), ["app:a.js", "app:b.js"]);
    // W publishes keys it made before both. The names are no longer known.
    for table in [
        "test_file_keys SET key='k'",
        "known_states SET validity='current'",
    ] {
        db.execute(&format!("UPDATE main.{table} WHERE worktree_id='w'"), [])
            .unwrap();
    }
    publish(&mut db, "w", object! {}, Some(0));
    assert_eq!(withheld(&db, "w"), ["app:a.js", "app:b.js", "app:c.js"]);
    assert_eq!(told(&mut db, 0).unwrap().len(), 3);
    assert!(withheld(&db, "peer").is_empty());
}

#[test]
fn two_worktrees_that_grow_together_each_take_the_other_s_file() {
    let mut db = database();
    let row = |path| object! {"observed" => array![reads("app", path, "x")]};
    publish(&mut db, "peer", row("a.js"), None);
    publish(&mut db, "w", row("b.js"), None);
    assert_eq!(withheld(&db, "w"), ["app:a.js"]);
    assert_eq!(withheld(&db, "peer"), ["app:b.js"]);
}

/// 032-546: a store had 4110 roots and 93 with a key.
#[test]
fn a_growth_asks_only_the_roots_with_a_key_or_a_state() {
    let db = database();
    db.execute_batch(
        "DELETE FROM worktree_environment_hashes; DELETE FROM main.test_file_keys;
        DELETE FROM main.known_states;
        INSERT INTO worktree_environment_hashes(worktree_id,project,hash,recorded_at)
            SELECT value,'app','e',1 FROM json_each('[\"by\",\"empty\",\"keyed\",\"state\"]');
        INSERT INTO main.test_file_keys VALUES ('by','app','a.js','k',1,NULL),
            ('keyed','app','a.js','k',1,NULL),('other','app','a.js','k',1,NULL);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity)
            VALUES ('state',1,'pass','current');",
    )
    .unwrap();
    let roots: Vec<String> = db
        .prepare(PEERS)
        .unwrap()
        .query_map(["by"], |r| r.get(0))
        .unwrap()
        .collect::<Result<_>>()
        .unwrap();
    assert_eq!(roots, ["keyed", "state"]);
}

#[test]
fn a_late_inventory_needs_an_unbroken_file_only_history() {
    for why in ["files", "gap", "startup", "glob"] {
        let mut db = database();
        let mut history = History::default();
        for path in ["a.js", "b.js"] {
            let mut report = object! {"observed" => array![reads("app", path, "x")]};
            let mut globs = vec![];
            if path == "a.js" {
                if why == "glob" {
                    globs.push(GlobListings {
                        project: "app".into(),
                        module: "m.js".into(),
                        listings: vec!["./".into()],
                    });
                }
                if why == "startup" {
                    report = object! {"observed" => array![reads("app", path, "x")], "environmentObserved"=>array![object!{"project"=>"app", "paths"=>array!["setup.js"]}]};
                }
            }
            let delta = Delta::new(Some(&report), globs).unwrap();
            let tx = db.transaction().unwrap();
            let (_, _, step) = super::publish(&tx, "peer", &delta, None).unwrap();
            tx.commit().unwrap();
            if why != "gap" || path != "a.js" {
                history = history.next(step.unwrap());
            }
        }
        let tx = db.transaction().unwrap();
        tx.execute_batch(
            "UPDATE main.test_file_keys SET key='k'; UPDATE main.known_states SET validity='current'",
        )
        .unwrap();
        let mut late = Publication {
            stamp: 0,
            history: Some(&history),
            missed: Some(vec![]),
        };
        super::publish(&tx, "w", &Delta::default(), Some(&mut late)).unwrap();
        tx.commit().unwrap();
        assert_eq!(late.missed.is_some(), why == "files", "{why}");
        let mut expected = vec!["app:a.js", "app:b.js"];
        if why != "files" {
            expected.push("app:c.js");
        }
        assert_eq!(withheld(&db, "w"), expected, "{why}");
        assert_eq!(told(&mut db, 0).unwrap().len(), expected.len());
    }
}

/// 032-1332: W made its keys before B's commit, and writes them after it. The
/// commit lists a folder whole that the store had, and is kept as a step: so W
/// loses the key of that file alone, and both sides then follow the steps.
#[test]
fn a_crossing_inventory_loses_only_the_file_that_listed_a_known_folder_whole() {
    let mut db = database();
    let mut history = History::default();
    let folder = |path: &str, whole: &[&str]| {
        object! {
            "testFile" => object! { "project" => "app", "path" => path },
            "directories" => array!["src"], "recursive" => whole.to_vec()
        }
    };
    let mut write = |db: &mut Connection, by: &str, row: Value, at: Option<u64>| {
        let delta = Delta::new(Some(&object! {"observed" => array![row]}), vec![]).unwrap();
        let tx = db.transaction().unwrap();
        let mut late = at.map(|stamp| Publication {
            stamp,
            history: Some(&history),
            missed: Some(vec![]),
        });
        let (growth, _, step) = super::publish(&tx, by, &delta, late.as_mut()).unwrap();
        let missed = late.and_then(|l| l.missed);
        tx.commit().unwrap();
        history = history.next(step.unwrap());
        (growth, missed, history.since(1, growth.after))
    };
    let _ = write(&mut db, "peer", folder("b.js", &[]), None);
    let _ = write(&mut db, "peer", folder("b.js", &["src"]), None);
    // The keys that W writes are from before the second commit.
    for table in [
        "test_file_keys SET key='k'",
        "known_states SET validity='current'",
    ] {
        db.execute(&format!("UPDATE main.{table}"), []).unwrap();
    }
    let (growth, missed, steps) = write(&mut db, "w", reads("app", "a.js", "x"), Some(1));
    assert_eq!((growth.before, growth.after), (2, 3));
    let b = TestFileRef::new("app", "b.js");
    assert_eq!(missed, Some(vec![b.clone()]));
    assert_eq!(withheld(&db, "w"), ["app:b.js"]);
    assert_eq!(told(&mut db, 1), Some(vec![b]));
    assert_eq!(withheld(&db, "peer"), ["app:a.js"]);
    // Each of them goes on from stamp 1 or 2 by these two steps.
    let steps = steps.unwrap();
    assert_eq!(steps.len(), 2);
    let full = crate::inventory::load(&db.transaction().unwrap()).unwrap();
    let rows = full.observed.unwrap();
    assert_eq!(
        steps[0].observed.as_ref().unwrap()["observed"][0],
        rows["observed"][1]
    );
    assert_eq!(
        steps[1].observed.as_ref().unwrap()["observed"][0],
        rows["observed"][0]
    );
}
