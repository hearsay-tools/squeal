pub(super) mod recovery;
use super::*;
use crate::{consumers, results, test_news};
use rusqlite::{Error, Result, params};
use squeal_engine::{
    assembly::PendingRun,
    outcomes::{Completion, Current, Outcomes, Selection},
    revision::{Batch, Candidate, Disk, HeadState, Ledger, Trigger},
};
use squeal_hooks::{Harness, Origin, news};
use squeal_json::{Value, array, object};
use squeal_keys::files::ObjectFormat;
use squeal_store::repos::TestFileRef;
use std::{fs, os::unix::fs::PermissionsExt};

fn fixture() -> (tempfile::TempDir, Scratch, Connection) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let db = Database::new(&scratch, StoreKind::Main)
        .unwrap()
        .writer(true)
        .unwrap();
    (tmp, scratch, db)
}

fn register(tx: &Transaction<'_>, wt: &str) -> Result<consumers::Pin> {
    Ok(consumers::open(
        tx,
        &consumers::Key::new(wt, "a", "main")?,
        &Origin::Register,
        &consumers::Facts::new(1, Harness::OpenCode),
    )?
    .consumer)
}

// Real writer witnesses, one file state and one named check per file.
fn seed(tx: &Transaction<'_>, wt: &str, paths: &[String], fail: bool) -> Result<consumers::Pin> {
    let dir = tempfile::tempdir().unwrap();
    let mut disk = Disk::new(dir.path(), ObjectFormat::Sha1, || 4_000_000_000_000).unwrap();
    let mut ledger = Ledger::default();
    let mut out = Outcomes::new(wt, news::TempRoots::new(&["/tmp"]));
    let mut files = vec![];
    let mut completed = vec![];
    let mut results = vec![];
    let mut candidates = vec![];
    tx.execute(
        "INSERT INTO revisions VALUES(?,1,10,NULL,1,'watch','[]')",
        [wt],
    )?;
    for path in paths {
        let file = TestFileRef::new("app", path);
        let input = ledger.intern(path.as_bytes()).unwrap();
        fs::write(dir.path().join(path), "source").unwrap();
        candidates.push(Candidate::file(input));
        completed.push(file.json());
        files.push(Selection::new(file, "K", vec![input]));
        let errors = if fail {
            array![
                object! {"name"=>"Error","message"=>"bad","stack"=>"at src:1:2\nat x:3:4","location"=>object!{"path"=>"src","line"=>1,"column"=>2},"diff"=>Value::Null}
            ]
        } else {
            array![]
        };
        results.push(object! {
            "check"=>object!{"kind"=>"test","project"=>"app","testPath"=>path,"fullName"=>"case"},
            "outcome"=>if fail {"fail"} else {"pass"},"durationMs"=>1,"errors"=>errors,"location"=>Value::Null
        });
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES(?,'app',?,'K',1,NULL)",
            params![wt, path],
        )?;
    }
    let staged = ledger
        .stage(
            &mut disk,
            Batch {
                trigger: Trigger::Watch,
                created_at: 10,
                head: HeadState {
                    head: None,
                    dirty: true,
                    unmerged: None,
                },
                candidates,
            },
        )
        .unwrap();
    ledger.accept(staged).unwrap();
    out.start(1, "run", &ledger, files).unwrap();
    let report = object! {"end"=>"completed","durationMs"=>1,"failure"=>Value::Null,
    "completedFiles"=>completed,"fileErrors"=>array![],"results"=>results};
    let batch = out
        .finish(
            1,
            Completion::Report(&report),
            &ledger,
            &mut disk,
            25,
            |_| Some(Current::local("K")),
        )
        .unwrap();
    let captured = results::Captured::try_from(PendingRun {
        batch,
        started_at: 11,
        log_dir: dir.path(),
    })
    .unwrap();
    results::apply(tx, &captured)?;
    assert_eq!(results::load(tx, wt)?.len(), paths.len());
    register(tx, wt)
}

#[test]
fn large_writes_use_the_main_writers_cache_and_memory_temp_store() -> Result<()> {
    let (_tmp, scratch, mut db) = fixture();
    let settings = |db: &Connection| -> Result<(i64, i64)> {
        db.query_row(
            "SELECT cache_size, temp_store FROM pragma_cache_size, pragma_temp_store",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
    };
    assert_eq!(settings(&db)?, (-16384, 2));
    let tx = db.transaction()?;
    // Force the temporary database above the default cache size. A file-backed
    // temp database reports `delete`, even when its filename is hidden.
    tx.execute_batch(
        "CREATE TEMP TABLE copies AS SELECT zeroblob(8388608) AS data;
                      UPDATE copies SET data=zeroblob(4194304)",
    )?;
    let journal: String = tx.query_row("PRAGMA temp.journal_mode", [], |r| r.get(0))?;
    assert_eq!(journal, "memory");
    tx.rollback()?;
    db.execute_batch("PRAGMA shrink_memory")?;
    Database::new(&scratch, StoreKind::Main)
        .unwrap()
        .validate(&db)
        .unwrap();
    assert_eq!(settings(&db)?, (-16384, 2));
    let reader = snapshot(&scratch, StoreKind::Main, |tx| settings(tx)).unwrap();
    assert_eq!(reader, settings(&Connection::open_in_memory()?)?);
    Ok(())
}

#[test]
fn snapshot_always_checks_live_schema_and_pragmas() -> io::Result<()> {
    let (_tmp, scratch, main) = fixture();
    for kind in StoreKind::ALL {
        let db = if kind == StoreKind::Main {
            None
        } else {
            Some(Database::new(&scratch, kind)?.writer(true)?)
        };
        let db = db.as_ref().unwrap_or(&main);
        let check = || snapshot(&scratch, kind, |_| Ok(()));
        check()?;
        db.execute_batch("PRAGMA user_version=9").unwrap();
        assert_eq!(check().unwrap_err().kind(), io::ErrorKind::InvalidData);
        db.execute_batch("PRAGMA user_version=1; CREATE TABLE unexpected(id)")
            .unwrap();
        assert_eq!(check().unwrap_err().kind(), io::ErrorKind::InvalidData);
        db.execute_batch("DROP TABLE unexpected").unwrap();
        check()?;
    }
    Ok(())
}

#[cfg(not(debug_assertions))]
#[test]
#[ignore = "isolated release timing on boat.dev"]
fn snapshot_and_news_timings() -> Result<()> {
    fn median(mut f: impl FnMut()) -> Duration {
        f();
        let mut samples = std::array::from_fn::<_, 21, _>(|_| {
            let start = std::time::Instant::now();
            f();
            start.elapsed()
        });
        samples.sort_unstable();
        samples[10]
    }
    for n in [500, 2000] {
        let (_tmp, scratch, mut db) = fixture();
        let tx = db.transaction()?;
        let paths: Vec<_> = (0..n).map(|i| format!("case-{i}.test.js")).collect();
        let pin = seed(&tx, "root", &paths, false)?;
        tx.commit()?;
        let open = median(|| snapshot(&scratch, StoreKind::Main, |_| Ok(())).unwrap());
        snapshot(&scratch, StoreKind::Main, |tx| {
            let read = test_news::read(tx, &pin, 0, None)?;
            assert_eq!(
                read.snapshot(&news::TempRoots::new(&["/tmp"])).states.len(),
                2 * n
            );
            let full = median(|| {
                std::hint::black_box(test_news::read(tx, &pin, 0, None).unwrap());
            });
            let guard = median(|| assert!(read.guard().revalidate(tx).unwrap()));
            eprintln!("{n} files: snapshot={open:?} read={full:?} revalidate={guard:?}");
            Ok(())
        })
        .unwrap();
    }
    Ok(())
}

#[test]
fn orphan_witness_is_a_change_not_damage() -> Result<()> {
    let (_tmp, _scratch, mut db) = fixture();
    let tx = db.transaction()?;
    let pin = seed(&tx, "root", &["x".into()], false)?;
    let read = test_news::read(&tx, &pin, 0, None)?;
    tx.execute("DELETE FROM main.test_file_keys", [])?;
    assert!(!read.guard().revalidate(&tx)?);
    Ok(())
}

#[test]
fn witness_order_matches_point_reads() -> Result<()> {
    use squeal_json::{array, to_string};
    use test_news::Budget;
    let (_tmp, _scratch, mut db) = fixture();
    let tx = db.transaction()?;
    let wt = "w\"\\%_🦀";
    // '"' precedes 'A' in SQL; its escaped spelling follows 'A' in JSON.
    let pin = seed(&tx, wt, &["\"quoted".into(), "A".into(), "é".into()], false)?;
    let read = test_news::read(&tx, &pin, 0, None)?;
    let sibling = format!(
        "dev.results.{}",
        to_string(&array![format!("{wt}2"), "app", "A"])
    );
    tx.execute("INSERT INTO meta VALUES(?,'broken')", [sibling])?;
    tx.execute(
        "INSERT INTO main.test_file_keys VALUES(?,'app','new',NULL,1,NULL)",
        [wt],
    )?;
    let mut point = Budget::default();
    let mut files = tx.prepare("SELECT project,path,key,pending,revision FROM test_file_keys WHERE worktree_id=? ORDER BY project,path")?;
    let mut rows = files.query([wt])?;
    let mut meta = tx.prepare("SELECT key,value FROM meta WHERE key=?")?;
    while let Some(row) = rows.next()? {
        point.row(row)?;
        let key = format!(
            "dev.results.{}",
            to_string(&array![wt, "app", row.get_ref(1)?.as_str()?])
        );
        if let Some(r) = meta.query([key])?.next()? {
            point.row(r)?;
        }
    }
    let mut range = Budget::default();
    range.inventory(&tx, wt, |_, _, _| Ok(()))?;
    assert_eq!(point.finish(), range.finish());
    assert!(!read.guard().revalidate(&tx)?);
    assert_eq!(results::load(&tx, wt)?.len(), 3);
    Ok(())
}

#[test]
fn revalidation_matches_history() -> Result<()> {
    let (_tmp, _scratch, mut db) = fixture();
    let tx = db.transaction()?;
    let pin = seed(&tx, "root", &["x".into()], true)?;
    let original = test_news::read(&tx, &pin, 0, None)?;
    let guard = original.guard();
    assert!(
        original
            .snapshot(&news::TempRoots::new(&["/tmp"]))
            .states
            .iter()
            .any(|s| s.evidence.frame.is_some())
    );
    let parity = |expected: Result<bool>| {
        let full = match test_news::read(&tx, &pin, 0, None) {
            Ok(now) => Ok(guard.same_digest(now.guard())),
            Err(Error::QueryReturnedNoRows) => Ok(false),
            Err(e) => Err(e),
        };
        assert_eq!(full, expected);
        assert_eq!(guard.revalidate(&tx), full);
    };
    parity(Ok(true));
    // Left behind for a file that is not recorded: it says nothing.
    for sql in [
        r#"INSERT INTO meta VALUES('dev.results.["root","app","extra"]','bad')"#,
        r#"INSERT INTO meta VALUES('dev.results.["root",not-json','bad')"#,
    ] {
        tx.execute_batch("SAVEPOINT orphan")?;
        assert!(tx.execute(sql, [])? > 0);
        parity(Ok(true));
        tx.execute_batch("ROLLBACK TO orphan; RELEASE orphan")?;
    }
    for sql in [
        "UPDATE main.test_file_keys SET key=NULL",
        "UPDATE main.known_states SET validity='stale'",
        "UPDATE results SET run_id='other' WHERE outcome='fail'",
        "DELETE FROM meta WHERE key LIKE 'dev.results.%'",
        "DELETE FROM consumer_views",
        // Rows without their proof are unverified, not a reason to refuse.
        "UPDATE checks SET full_name='changed' WHERE kind='test'",
        "UPDATE main.known_states SET fingerprint='changed'",
        "DELETE FROM runs",
        "DELETE FROM main.known_states WHERE outcome='fail'",
        "UPDATE meta SET value='broken' WHERE key LIKE 'dev.results.%'",
        "DELETE FROM main.test_file_keys",
    ] {
        tx.execute_batch("SAVEPOINT movement")?;
        assert!(tx.execute(sql, [])? > 0);
        parity(Ok(false));
        tx.execute_batch("ROLLBACK TO movement; RELEASE movement")?;
    }
    let sql = "UPDATE failure_texts SET errors=printf('%*s', 70000000, '[]')";
    tx.execute_batch("SAVEPOINT damage")?;
    assert!(tx.execute(sql, [])? > 0);
    parity(Err(Error::InvalidQuery));
    tx.execute_batch("ROLLBACK TO damage; RELEASE damage")?;
    tx.execute_batch("SAVEPOINT missing; DROP TABLE runs")?;
    assert!(matches!(
        guard.revalidate(&tx),
        Err(Error::SqliteFailure(..))
    ));
    tx.execute_batch("ROLLBACK TO missing; RELEASE missing")?;
    assert!(pin.end(&tx, 2)?);
    parity(Ok(false));
    register(&tx, "root")?;
    parity(Ok(false));
    Ok(())
}
