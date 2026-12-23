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
    tx.execute("DELETE FROM test_file_keys WHERE worktree_id=?", [wt])
        .unwrap();
    let mut gone = vec![];
    if let Some(key) = key {
        tx.execute(
            "INSERT INTO test_file_keys VALUES (?, 'p', 'x.js', ?, 1, NULL)",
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
    let root = tempfile::tempdir().unwrap();
    let mut ledger = Ledger::default();
    let mut disk = Disk::new(root.path(), ObjectFormat::Sha1, || 4_000_000_000_000).unwrap();
    let mut out = Outcomes::new(wt, TempRoots::new(&["/tmp"]));
    let input = ledger.intern(b"x.js").unwrap();
    for (f, k) in history(db, wt) {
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
    let batch = out
        .finish(1, completion, &ledger, &mut disk, 25, |_| {
            Some(Current::local(if key == "stale" { "B" } else { key }))
        })
        .unwrap();
    Captured::try_from(PendingRun {
        batch,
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

/// The witness a Rust run leaves, for rows which a test wrote with SQL.
/// Without it a stored pass is not a verified result (032-545).
#[allow(dead_code)] // Not every test target that includes this file needs it.
pub fn prove(tx: &rusqlite::Transaction<'_>, wt: &str) -> rusqlite::Result<()> {
    use rusqlite::types::ValueRef;
    use sha2::{Digest, Sha256};
    fn feed(hash: &mut Sha256, row: &rusqlite::Row<'_>) -> rusqlite::Result<()> {
        for i in 0..row.as_ref().column_count() {
            match row.get_ref(i)? {
                ValueRef::Null => hash.update(b"N"),
                ValueRef::Integer(n) => {
                    hash.update(b"I");
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Real(n) => {
                    hash.update(b"R");
                    hash.update(n.to_le_bytes());
                }
                ValueRef::Text(s) => {
                    hash.update(b"T");
                    hash.update((s.len() as u64).to_le_bytes());
                    hash.update(s);
                }
                ValueRef::Blob(_) => panic!("no blobs"),
            }
        }
        Ok(())
    }
    tx.execute(
        "INSERT OR REPLACE INTO runs(id,worktree_id,revision,test_files,log_dir,started_at,ended_at,end_state)
         VALUES('proof',?,1,'[]','/tmp/log',1,2,'completed')",
        [wt],
    )?;
    let mut run = Sha256::new();
    tx.query_row(
        "SELECT id,worktree_id,revision,test_files,checkpoint_id,log_dir,started_at,ended_at,end_state
         FROM runs WHERE id='proof'",
        [],
        |r| feed(&mut run, r),
    )?;
    let run = run.finalize();
    let mut files =
        tx.prepare("SELECT project,path,key FROM test_file_keys WHERE worktree_id=?")?;
    let files = files
        .query_map([wt], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
        .collect::<rusqlite::Result<Vec<(String, String, Option<String>)>>>()?;
    for (project, path, file_key) in files {
        let mut rows = tx.prepare(
            "SELECT s.check_id,c.kind,c.full_name,s.outcome,s.duration_ms,s.location_path,
             s.location_line,s.location_column,s.summary,s.fingerprint,s.observed_at,s.commit_sha,
             s.origin_kind,s.origin_worktree,s.origin_commit
             FROM checks c JOIN known_states s ON s.check_id=c.id WHERE s.worktree_id=?
             AND c.project=? AND c.test_path=? ORDER BY c.kind,c.full_name",
        )?;
        let args = params![wt, project, path];
        let order = rows
            .query_map(args, |r| r.get::<_, i64>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let key = format!(
            "dev.results.{}",
            squeal_json::to_string(&array![wt, &project, &path])
        );
        let body = squeal_json::to_string(&object! {
            "run" => "proof", "revision" => 1, "commit" => Value::Null, "dirty" => false,
            "at" => 1, "key" => file_key.as_ref(), "remote" => Value::Null,
            "order" => order.into_iter().map(Value::from).collect::<Vec<_>>(),
        });
        let mut hash = Sha256::new();
        hash.update(run);
        hash.update(&key);
        hash.update(&body);
        let mut rows = rows.query(args)?;
        while let Some(row) = rows.next()? {
            feed(&mut hash, row)?;
        }
        let sum = squeal_keys::digest::hex(&hash.finalize());
        tx.execute(
            "INSERT OR REPLACE INTO meta VALUES(?,?)",
            params![key, format!("{sum}:{body}")],
        )?;
    }
    Ok(())
}
