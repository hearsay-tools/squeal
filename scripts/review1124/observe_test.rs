// Probe-only unit at the private observation boundary. Product binary is built
// from the pristine commit before this module is appended.
#[cfg(test)]
mod review_r3_non_damage {
    use super::*;
    use std::sync::{Arc,atomic::{AtomicBool,Ordering::Relaxed}};
    use rusqlite::{Connection,OpenFlags,ErrorCode};
    fn assert_not_damage(db: &super::super::database::Database,flag:&AtomicBool,error:rusqlite::Error,wanted:ErrorCode) {
        assert_eq!(error.sqlite_error_code(),Some(wanted),"{error:?}");
        db.observe(&io::Error::other(error));
        assert!(!flag.load(Relaxed));
        assert!(!db.scratch.database(StoreKind::Main).unwrap().with_extension("sqlite.check-failed").exists());
    }
    #[test]
    fn real_sqlite_non_damage_errors_leave_a_healthy_main_unmarked() {
        let temp=tempfile::tempdir().unwrap();
        assert!(!temp.path().starts_with("/tmp"));
        assert!(std::process::Command::new("git").args(["init","-q"]).arg(temp.path()).status().unwrap().success());
        let mut layout=Scratch::ensure_live(temp.path()).unwrap();
        let flag=Arc::new(AtomicBool::new(false));layout.damaged=Some(flag.clone());
        let store=super::super::database::Database::new(&layout,StoreKind::Main).unwrap();
        let mut db=store.writer(true).unwrap();
        let path=layout.database(StoreKind::Main).unwrap();
        let other=Connection::open(&path).unwrap();other.busy_timeout(Duration::ZERO).unwrap();
        db.execute_batch("BEGIN IMMEDIATE").unwrap();
        let error=other.execute_batch("BEGIN IMMEDIATE").unwrap_err();
        assert_not_damage(&store,&flag,error,ErrorCode::DatabaseBusy);
        db.execute_batch("ROLLBACK").unwrap();
        let readonly=Connection::open_with_flags(&path,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();
        let error=readonly.execute("INSERT INTO meta VALUES ('readonly','x')",[]).unwrap_err();
        assert_not_damage(&store,&flag,error,ErrorCode::ReadOnly);
        db.progress_handler(50,Some(||true));
        let error=db.query_row("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<1000000) SELECT sum(i) FROM n",[],|r|r.get::<_,i64>(0)).unwrap_err();
        assert_not_damage(&store,&flag,error,ErrorCode::OperationInterrupted);
        db.progress_handler(0,None::<fn()->bool>);
        let count:i64=db.query_row("PRAGMA page_count",[],|r|r.get(0)).unwrap();
        db.execute_batch(&format!("PRAGMA max_page_count={count}")).unwrap();
        let error=db.execute("INSERT INTO meta VALUES ('full',?)",["x".repeat(2*1024*1024)]).unwrap_err();
        assert_not_damage(&store,&flag,error,ErrorCode::DiskFull);
        let a=Connection::open_with_flags("file:review-r3-lock?mode=memory&cache=shared",OpenFlags::SQLITE_OPEN_READ_WRITE|OpenFlags::SQLITE_OPEN_CREATE|OpenFlags::SQLITE_OPEN_URI|OpenFlags::SQLITE_OPEN_SHARED_CACHE).unwrap();
        let b=Connection::open_with_flags("file:review-r3-lock?mode=memory&cache=shared",OpenFlags::SQLITE_OPEN_READ_WRITE|OpenFlags::SQLITE_OPEN_CREATE|OpenFlags::SQLITE_OPEN_URI|OpenFlags::SQLITE_OPEN_SHARED_CACHE).unwrap();
        a.execute_batch("CREATE TABLE t(v); BEGIN; INSERT INTO t VALUES (1)").unwrap();
        let error=b.query_row("SELECT count(*) FROM t",[],|r|r.get::<_,i64>(0)).unwrap_err();
        assert_not_damage(&store,&flag,error,ErrorCode::DatabaseLocked);
        println!("OBSERVE: real BUSY, LOCKED, READONLY, INTERRUPT and FULL left healthy main unmarked and damage flag false");
    }
}
