use rusqlite::{Connection, params};
use squeal_daemon::results::{self, Captured, Notification};
use squeal_engine::{assembly::PendingRun, outcomes::*, revision::*};
use squeal_json::{Value, array, object};
use squeal_keys::{files::ObjectFormat, volatile::TempRoots};
use squeal_store::repos::TestFileRef;
use std::{fs, path::Path};

pub fn file() -> TestFileRef {
    TestFileRef::new("p", "x.js")
}

pub fn inventory(db: &mut Connection, wt: &str, key: Option<&str>) {
    let tx = db.transaction().unwrap();
    tx.execute("DELETE FROM main.test_file_keys WHERE worktree_id=?", [wt])
        .unwrap();
    let mut gone = vec![];
    if let Some(key) = key {
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES (?, 'p', 'x.js', ?, 1, NULL)",
            params![wt, key],
        )
        .unwrap();
    } else {
        gone.push(file());
    }
    results::reclassify(&tx, wt, &gone).unwrap();
    tx.commit().unwrap();
}

pub fn history(db: &mut Connection, wt: &str) -> Vec<(TestFileRef, Known)> {
    results::load(&db.transaction().unwrap(), wt).unwrap()
}

pub fn apply(db: &mut Connection, batch: &Captured) -> Vec<Notification> {
    let tx = db.transaction().unwrap();
    let notes = results::apply(&tx, batch).unwrap();
    tx.commit().unwrap();
    notes
}

pub fn report(cases: &[(&str, &str)]) -> Value {
    let mut rows = vec![];
    for &(name, outcome) in cases {
        let errors = if outcome == "fail" {
            array![object! {
                "name" => "Error", "message" => "\x1b[38:5:123moops\x1b[0m", "stack" => Value::Null,
                "location" => object! {"path" => "src.js", "line" => 3, "column" => 9},
                "diff" => Value::Null,
            }]
        } else {
            array![]
        };
        rows.push(object! {
            "check" => object! {
                "kind" => "test", "project" => "p", "testPath" => "x.js", "fullName" => name,
            },
            "outcome" => outcome, "durationMs" => 1.5, "errors" => errors,
            "location" => object! {"path" => "x.js", "line" => 1, "column" => 2},
        });
    }
    object! {
        "end" => "completed", "durationMs" => 5, "failure" => Value::Null,
        "completedFiles" => array![file().json()], "fileErrors" => array![], "results" => rows,
    }
}

pub fn batch(
    db: &mut Connection,
    wt: &str,
    key: &str,
    id: &str,
    completion: Completion<'_>,
) -> Captured {
    selected(db, wt, key, id, completion, &["p"])
}

pub fn selected(
    db: &mut Connection,
    wt: &str,
    key: &str,
    id: &str,
    completion: Completion<'_>,
    projects: &[&str],
) -> Captured {
    by_runner(db, wt, key, id, completion, projects, "")
}

pub fn by_runner(
    db: &mut Connection,
    wt: &str,
    key: &str,
    id: &str,
    completion: Completion<'_>,
    projects: &[&str],
    runner: &str,
) -> Captured {
    edited(db, wt, key, id, completion, projects, runner, |_| {})
}

/// `edit` what the engine gives to the store.
#[allow(clippy::too_many_arguments)]
pub fn edited(
    db: &mut Connection,
    wt: &str,
    key: &str,
    id: &str,
    completion: Completion<'_>,
    projects: &[&str],
    runner: &str,
    edit: impl FnOnce(&mut ResultBatch),
) -> Captured {
    let root = tempfile::tempdir().unwrap();
    let mut ledger = Ledger::default();
    let mut disk = Disk::new(root.path(), ObjectFormat::Sha1, || 4_000_000_000_000).unwrap();
    let mut out = Outcomes::new(wt, TempRoots::new(&["/tmp"]));
    let input = ledger.intern(b"x.js").unwrap();
    for (f, k) in history(db, wt) {
        if f.path != file().path {
            continue;
        }
        out.seed(&ledger, &f, k).unwrap();
    }
    for name in ["x.js", "unrelated"] {
        fs::write(root.path().join(name), "source").unwrap();
        let candidate = Candidate::file(ledger.intern(name.as_bytes()).unwrap());
        let staged = ledger
            .stage(
                &mut disk,
                Batch {
                    trigger: Trigger::Watch,
                    created_at: 10,
                    head: HeadState {
                        head: Some(name.into()),
                        dirty: true,
                        unmerged: None,
                    },
                    candidates: vec![candidate],
                },
            )
            .unwrap();
        ledger.accept(staged).unwrap();
        if name == "x.js" {
            out.start(
                1,
                id,
                &ledger,
                projects
                    .iter()
                    .map(|&project| {
                        Selection::new(TestFileRef::new(project, "x.js"), key, vec![input])
                    })
                    .collect(),
            )
            .unwrap();
        }
    }
    out.words(
        1,
        Words {
            runner: runner.into(),
            ..Default::default()
        },
    );
    let batch = out
        .finish(1, completion, &ledger, &mut disk, 25, |_| {
            Some(Current::local(if key == "stale" { "B" } else { key }))
        })
        .unwrap();
    let mut batch = batch.clone();
    edit(&mut batch);
    Captured::try_from(PendingRun {
        batch: &batch,
        started_at: 11,
        log_dir: Path::new("/tmp/log"),
    })
    .unwrap()
}

pub fn run(
    db: &mut Connection,
    wt: &str,
    key: &str,
    id: &str,
    cases: &[(&str, &str)],
) -> Vec<Notification> {
    let b = batch(db, wt, key, id, Completion::Report(&report(cases)));
    apply(db, &b)
}
