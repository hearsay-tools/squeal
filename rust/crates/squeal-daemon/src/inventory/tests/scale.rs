//! A revision withdraws all claims before the next inventory. Six cases and
//! the file check per test make restoration dominate the one-file edit.
use super::*;
use crate::{ledger, results};
mod replay;
mod verify;
use rusqlite::{TransactionBehavior, types::Value as Sql};
use squeal_engine::{
    assembly::ExactInputs,
    keying::Imports,
    outcomes::{Check, Known, Outcome, Provenance, State},
    revision::{Batch, Candidate, FileStat, HeadState, Ledger, Source, Trigger},
};
use squeal_keys::digest::sha256_hex;
use std::time::{Duration, Instant};
use verify::snapshot;

// worktree_id("/repo")
const ROOT: &str = "816fc349d3faebf8";

struct Files(i64);
impl Source for Files {
    fn stat(&mut self, _: &[u8]) -> std::io::Result<Option<FileStat>> {
        Ok(Some(FileStat {
            mtime_ms: self.0 as f64,
            ctime_ms: 1.,
            size: 123,
            inode: 1,
        }))
    }
    fn hash(&mut self, path: &[u8]) -> std::io::Result<Option<String>> {
        Ok(Some(sha256_hex(&[path, &self.0.to_be_bytes()])))
    }
    fn now(&mut self) -> i64 {
        10000
    }
}

fn revision(
    db: &mut Connection,
    ledger: &mut Ledger,
    rev: i64,
    names: &[Vec<u8>],
) -> ledger::Inventory {
    let tx = db.transaction().unwrap();
    if rev == 1 {
        assert_eq!(
            ledger::register(&tx, "/repo", "/repo/.git", true, 0).unwrap(),
            ROOT
        );
    }
    let base = ledger::load(&tx, ROOT).unwrap();
    let candidates = names
        .iter()
        .take(if rev == 1 { names.len() } else { 1 })
        .map(|name| Candidate::file(ledger.intern(name).unwrap()))
        .collect();
    let batch = Batch {
        trigger: Trigger::Watch,
        created_at: rev,
        head: HeadState {
            head: None,
            dirty: true,
            unmerged: None,
        },
        candidates,
    };
    let stage = ledger.stage(&mut Files(rev), batch).unwrap();
    let pass = ledger::Revision::capture(&base.cursor, ROOT, ledger, &stage).unwrap();
    let cursor = ledger::apply(&tx, &pass).unwrap();
    if rev == 2 {
        assert!(results::invalidate(&tx, ROOT, None).unwrap());
    }
    tx.commit().unwrap();
    ledger.accept(stage).unwrap();
    let inputs = ExactInputs {
        worktree: ROOT.into(),
        revision: rev,
        names: names.to_vec(),
    };
    ledger::Inventory::capture(&cursor, ledger, inputs).unwrap()
}

fn fixture(pairs: usize) -> (Inventory, Vec<Vec<u8>>) {
    let mut ledger = Ledger::default();
    let mut files = HashMap::new();
    let mut names = Vec::new();
    for i in 0..pairs {
        let test = format!("test/{i:04}.test.ts");
        let source = format!("src/{i:04}.ts");
        names.extend([test.as_bytes().to_vec(), source.as_bytes().to_vec()]);
        let dep = ledger.intern(source.as_bytes()).unwrap();
        let path = ledger.intern(test.as_bytes()).unwrap();
        let walk = capture::pack(
            &ledger,
            &[
                Imports {
                    path,
                    static_paths: vec![dep],
                    dynamic: vec![],
                }
                .into(),
                Imports {
                    path: dep,
                    static_paths: vec![],
                    dynamic: vec![],
                }
                .into(),
            ],
        )
        .unwrap();
        let paths = to_string(&array![&source, &test]);
        files.insert(
            TestFileRef::new("app", test),
            File {
                never: None,
                pending: None,
                key: Some(sha256_hex(&[paths.as_bytes()])),
                paths: paths.into(),
                walk: Some(walk.into()),
                has_view: true,
            },
        );
    }
    let project = Project {
        hash: "env".into(),
        descriptor: r#"{"project":"app","runnerName":"vitest"}"#.into(),
        files: "[]".into(),
        roots: "[]".into(),
        imports: Packed {
            hash: String::new(),
            bytes: vec![],
        }
        .into(),
    };
    (
        Inventory {
            runtime: None,
            tentative: false,
            partial: false,
            worktree: ROOT.into(),
            revision: 1,
            at: 100,
            projects: HashMap::from([("app".into(), project)]),
            files,
            failed: Default::default(),
        },
        names,
    )
}

fn seed_history(db: &mut Connection, inv: &Inventory) {
    let tx = db.transaction().unwrap();
    tx.execute(
        "INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed')",
        [],
    )
    .unwrap();
    let states: Vec<_> = (0..7)
        .map(|i| State {
            check: if i == 0 {
                Check::File
            } else {
                Check::Test(format!("test {i}").into())
            },
            outcome: Outcome::Pass,
            duration_ms: Some(15.),
            location: None,
            summary: None,
            fingerprint: None,
        })
        .collect();
    let known = inv
        .files
        .iter()
        .map(|(f, row)| {
            (
                f.clone(),
                Known {
                    key: row.key.clone(),
                    run: Provenance {
                        worktree: "peer".into(),
                        run_id: "run".into(),
                        revision: 1,
                        commit: Some("a".repeat(40)),
                        dirty: false,
                    },
                    recorded_at: 101,
                    seen_at: None,
                    remote: None,
                    states: states.clone(),
                },
            )
        })
        .collect();
    assert!(
        results::dormant::adopt(&tx, ROOT, &known, 1, 101)
            .unwrap()
            .0
            .is_empty()
    );
    tx.commit().unwrap();
}

fn publish(
    db: &mut Connection,
    inv: &Inventory,
    exact: Option<&ledger::Inventory>,
    rollback: bool,
) -> Duration {
    let changes = db.total_changes();
    let tx = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .unwrap();
    let start = Instant::now();
    let removed = inv.replace(&tx).unwrap();
    let lists = start.elapsed();
    Delta::default().merge(&tx).unwrap();
    results::reclassify(&tx, ROOT, &removed).unwrap();
    let classified = start.elapsed() - lists;
    if let Some(exact) = exact {
        ledger::replace_exact(&tx, exact).unwrap();
    }
    if rollback {
        tx.rollback().unwrap()
    } else {
        tx.commit().unwrap()
    }
    let elapsed = start.elapsed();
    eprintln!(
        "revision={} rollback={rollback} inventory={lists:?} classify={classified:?} hold={elapsed:?} changes={}",
        inv.revision,
        db.total_changes() - changes
    );
    elapsed
}

pub(super) fn exercise(pairs: usize) -> Duration {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Connection::open(dir.path().join("store.sqlite")).unwrap();
    db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; PRAGMA foreign_keys=ON")
        .unwrap();
    let sql = include_str!("../../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
        .unwrap();
    let (mut inv, names) = fixture(pairs);
    let mut ledger = Ledger::default();
    let mut longest = Duration::ZERO;
    for rev in [1, 2] {
        if rev == 2 {
            seed_history(&mut db, &inv);
            inv.revision = 2;
            inv.at = 200;
            inv.files
                .get_mut(&TestFileRef::new("app", "test/0000.test.ts"))
                .unwrap()
                .key = Some("b".repeat(64));
        }
        let exact = revision(&mut db, &mut ledger, rev, &names);
        let before = snapshot(&db);
        publish(&mut db, &inv, Some(&exact), true);
        assert!(snapshot(&db) == before);
        longest = longest.max(publish(&mut db, &inv, Some(&exact), false));
        // The row kept its old key to the listing, so its walk went with it.
        if rev == 2 {
            assert_eq!(snapshot(&db)["test_file_imports"].len(), pairs);
            super::super::mirror::age();
            let tx = db.transaction().unwrap();
            inv.sweep_all(&tx).unwrap();
            tx.commit().unwrap();
        }
        verify::committed(&mut db, &inv, &before, &names);
    }
    let before = snapshot(&db);
    let changes = db.total_changes();
    // Replay the inventory alone: the ledger deliberately rotates its seal.
    publish(&mut db, &inv, None, false);
    assert_eq!(
        db.total_changes() - changes,
        0,
        "identical replay rewrote inventory"
    );
    assert!(snapshot(&db) == before);
    longest
}

#[test]
fn bulk_restore_uses_exact_sqlite_ids_and_rejects_a_damaged_sibling() {
    let mut db = database();
    let (inv, _) = fixture(3);
    publish(&mut db, &inv, None, false);
    // SQLite assigns the next check an ID outside JS's exact integer range.
    db.execute(
        "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                VALUES (9007199254740992,'setup','app','setup','',0,1)",
        [],
    )
    .unwrap();
    seed_history(&mut db, &inv);
    db.execute_batch(
        "UPDATE main.known_states SET validity='stale';
        UPDATE main.known_states SET duration_ms=42 WHERE check_id=9007199254741001;",
    )
    .unwrap();
    publish(&mut db, &inv, None, false);
    let checks = snapshot(&db);
    for (i, row) in checks["known_states"].iter().enumerate() {
        let expected = if i / 7 == 1 { "stale" } else { "current" };
        assert_eq!(row[3], Sql::Text(expected.into()));
    }
}

#[test]
fn narrow_replay_matches_full_withdrawal_after_rollback() {
    let mut db = database();
    let (mut inv, _) = fixture(12);
    publish(&mut db, &inv, None, false);
    seed_history(&mut db, &inv);
    let file = |i| TestFileRef::new("app", format!("test/{i:04}.test.ts"));
    inv.revision = 2;
    inv.at = 200;
    inv.files.get_mut(&file(0)).unwrap().key = Some("new".into());
    inv.files.remove(&file(1));
    let renamed = inv.files.remove(&file(2)).unwrap();
    inv.files.insert(file(13), renamed);
    db.execute(
        "UPDATE main.test_file_keys SET pending='queued' WHERE path='test/0003.test.ts'",
        [],
    )
    .unwrap();
    let revision = "INSERT INTO revisions VALUES (?,2,200,NULL,0,'watch','[]')";
    db.execute(revision, [ROOT]).unwrap();
    let before = snapshot(&db);
    // D5 rotates these two random nonces on writes. Check the rotation
    // before comparing every deterministic cell, including all witnesses.
    let checked = |db: &Connection| {
        let mut after = snapshot(db);
        for name in [format!("states-marker.{ROOT}"), "closure-writes".into()] {
            let row = after
                .get_mut("meta")
                .unwrap()
                .iter_mut()
                .find(|r| r[0] == Sql::Text(name.clone()))
                .unwrap();
            assert!(!before["meta"].contains(row));
            assert!(
                matches!(&row[1],Sql::Text(s) if s.len()==16 && s.bytes().all(|b|b.is_ascii_hexdigit()))
            );
            row[1] = Sql::Null;
        }
        after
    };
    let expected = {
        // The writer has a new connection after each rollback.
        forget();
        let tx = db.transaction().unwrap();
        results::invalidate(&tx, ROOT, None).unwrap();
        assert!(results::settle(&tx, ROOT).unwrap());
        let removed = inv.replace(&tx).unwrap();
        results::reclassify(&tx, ROOT, &removed).unwrap();
        checked(&tx)
    };
    {
        // Rows that kept what they held come to the same (032-1256).
        forget();
        let tx = db.transaction().unwrap();
        results::invalidate(&tx, ROOT, None).unwrap();
        let removed = inv.replace(&tx).unwrap();
        results::reclassify(&tx, ROOT, &removed).unwrap();
        let kept = snapshot(&tx);
        for table in ["test_file_keys", "known_states", "checks"] {
            assert_eq!(kept[table], expected[table], "{table}");
        }
    }
    for commit in [false, true] {
        assert_eq!(snapshot(&db), before);
        forget();
        let tx = db.transaction().unwrap();
        results::invalidate_files(&tx, ROOT, &[file(0), file(4)]).unwrap();
        assert_eq!(
            tx.query_row(
                "SELECT count(*) FROM known_states WHERE validity='stale'",
                [],
                |r| r.get::<_, i64>(0)
            )
            .unwrap(),
            14
        );
        let (removed, changed) = inv.replace_tracked(&tx).unwrap();
        assert_eq!(changed.len(), 4);
        results::reclassify_files(&tx, ROOT, &removed, &changed).unwrap();
        inv.sweep_all(&tx).unwrap();
        assert_eq!(checked(&tx), expected);
        if commit {
            tx.commit().unwrap();
        }
    }
}
