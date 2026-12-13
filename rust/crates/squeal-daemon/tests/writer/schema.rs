use super::*;
use rusqlite::OpenFlags;
use std::os::unix::fs::symlink;

pub(super) fn external(scratch: &Scratch, kind: StoreKind) -> Connection {
    Connection::open_with_flags(
        scratch.database(kind).unwrap(),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .unwrap()
}

fn objects(db: &Connection) -> rusqlite::Result<Vec<String>> {
    db.prepare("SELECT coalesce(sql,name) FROM sqlite_schema ORDER BY type, name")?
        .query_map([], |r| r.get(0))?
        .collect()
}

#[test]
fn exact_contract_sections_pragmas_and_sidecars_across_restart() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        let contract = include_str!("../../../../../test/contracts/store/schema.sql");
        let marker = format!("-- database: {}\n", kind.file_name());
        let section = contract
            .split_once(&marker)
            .unwrap()
            .1
            .split("-- database: ")
            .next()
            .unwrap();
        let reference = Connection::open_in_memory().unwrap();
        reference.execute_batch(section).unwrap();
        let job = Job::new("A", Priority::Ledger, |tx| {
            let ok: bool = tx.query_row(
                "SELECT foreign_keys=1 AND journal_mode='wal' AND synchronous=1
              AND journal_size_limit=67108864 AND user_version=1 AND auto_vacuum=2
              AND page_size=4096 AND encoding='UTF-8' AND application_id=0
              FROM pragma_foreign_keys, pragma_journal_mode, pragma_synchronous,
              pragma_journal_size_limit, pragma_user_version, pragma_auto_vacuum,
              pragma_page_size, pragma_encoding, pragma_application_id",
                [],
                |r| r.get(0),
            )?;
            assert!(ok);
            tx.execute("INSERT INTO meta VALUES('persistent','1')", [])?;
            objects(tx)
        });
        assert_eq!(
            committed(writers.writer(kind).submit(job).unwrap()),
            objects(&reference).unwrap()
        );
        let db = scratch.database(kind).unwrap();
        for path in [
            db.with_extension("sqlite-wal"),
            db.with_extension("sqlite-shm"),
            db,
        ] {
            assert_eq!(path.metadata().unwrap().permissions().mode() & 0o777, 0o600);
        }
    }
    writers.close().unwrap();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        assert_eq!(snapshot(&scratch, kind, |tx| count(tx)).unwrap(), 1);
    }
    writers.close().unwrap();
}

#[test]
fn incompatible_version_or_ddl_is_not_adopted_or_repaired() {
    for (kind, mutation) in [
        (StoreKind::Main, "PRAGMA user_version=2"),
        (StoreKind::Code, "ALTER TABLE meta ADD COLUMN extra TEXT"),
        (StoreKind::Lint, "DROP INDEX views_by_check"),
    ] {
        let (_tmp, scratch) = fixture();
        let writers = Writers::open(&scratch).unwrap();
        let db = external(&scratch, kind);
        db.execute_batch(mutation).unwrap();
        let result = wait(
            writers
                .writer(kind)
                .submit(insert("A", Priority::Edit, "bad"))
                .unwrap(),
        );
        assert!(matches!(result, Completion::RolledBack { .. }));
        assert!(snapshot(&scratch, kind, |tx| count(tx)).is_err());
        writers.close().unwrap();
        assert!(Writers::open(&scratch).is_err());
        assert_eq!(count(&db).unwrap(), 0);
    }
}

#[test]
fn nonempty_version_zero_refused_before_wal_or_schema_write() {
    let (_tmp, scratch) = fixture();
    let db = external(&scratch, StoreKind::Main);
    db.execute_batch("CREATE TABLE original(v TEXT)").unwrap();
    let path = scratch.database(StoreKind::Main).unwrap();
    drop(db);
    let before = fs::read(&path).unwrap();
    assert!(Writers::open(&scratch).is_err());
    assert_eq!(before, fs::read(path).unwrap());
}

#[test]
fn snapshot_pins_a_single_read_only_view_across_intervening_commit() {
    let (_tmp, scratch) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    for kind in StoreKind::ALL {
        let db = external(&scratch, kind);
        snapshot(&scratch, kind, |tx| {
            assert!(tx.is_readonly(rusqlite::MAIN_DB)?);
            assert_eq!(count(tx)?, 0);
            db.execute("INSERT INTO meta VALUES('peer','1')", [])?;
            assert_eq!(count(tx)?, 0);
            Ok(())
        })
        .unwrap();
        assert_eq!(snapshot(&scratch, kind, |tx| count(tx)).unwrap(), 1);
    }
    writers.close().unwrap();
}

#[test]
fn reopens_recheck_paths_never_follow_or_create() {
    let (tmp, scratch) = fixture();
    let kind = StoreKind::Main;
    let writers = Writers::open(&scratch).unwrap();
    let writer = writers.writer(kind);
    let fail = Job::<()>::new("A", Priority::Edit, |_| Err(rusqlite::Error::InvalidQuery));
    assert!(matches!(
        wait(writer.submit(fail).unwrap()),
        Completion::RolledBack { .. }
    ));
    let path = scratch.database(kind).unwrap();
    let backup = tmp.path().join("original");
    fs::rename(&path, &backup).unwrap();
    let job = insert("A", Priority::Edit, "pending");
    let Completion::RolledBack { job, .. } = wait(writer.submit(job).unwrap()) else {
        panic!()
    };
    assert!(!path.exists());
    symlink(&backup, &path).unwrap();
    let Completion::RolledBack { job, .. } = wait(writer.submit(job).unwrap()) else {
        panic!()
    };
    assert!(snapshot(&scratch, kind, |tx| count(tx)).is_err());
    fs::rename(&backup, &path).unwrap();
    assert_eq!(committed(writer.submit(job).unwrap()), 1);
    writers.close().unwrap();
}
