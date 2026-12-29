//! 032-1150: the clock for unused walks is not a proof of stored data.
use super::*;

#[derive(Debug, Clone, Copy)]
enum Change {
    Edit,
    Environment,
    Foreign,
    Reopen,
    LastWalk,
    Withdrawal,
}

/// Count page requests and the subset SQLite had to read from the file.
#[allow(unsafe_code)]
fn pages(db: &Connection) -> (usize, usize) {
    use rusqlite::ffi;
    let read = |metric| {
        let mut now = 0;
        let mut peak = 0;
        // SAFETY: this test is the connection's only user. SQLite borrows
        // these two outputs for this call and does not keep either pointer.
        let rc = unsafe { ffi::sqlite3_db_status(db.handle(), metric, &mut now, &mut peak, 1) };
        assert_eq!(rc, ffi::SQLITE_OK);
        now as usize
    };
    let misses = read(ffi::SQLITE_DBSTATUS_CACHE_MISS);
    (misses + read(ffi::SQLITE_DBSTATUS_CACHE_HIT), misses)
}

fn seed(store: &mut Store, a: &Inventory, peers: usize) {
    store.publish(a);
    let tx = store.db.transaction().unwrap();
    for i in 1..=peers {
        tx.execute(
            "INSERT INTO test_file_imports SELECT project,path,key||?1,environment,imports,1
            FROM test_file_imports WHERE key NOT LIKE '%/%'",
            [format!("/{i}")],
        )
        .unwrap();
        tx.execute(
            "INSERT INTO test_file_keys SELECT ?1,project,path,key||?1,revision,pending
            FROM test_file_keys WHERE worktree_id='a'",
            [format!("/{i}")],
        )
        .unwrap();
    }
    tx.commit().unwrap();
    mirror::age();
}

fn edits(n: usize, peers: usize, change: Change, edits: usize) -> usize {
    let mut store = Store::new();
    let mut a = listing("a", n);
    seed(&mut store, &a, peers);
    let (mut passes, mut rows, mut files, mut requests, mut misses) = (0, 0, 0, 0, 0);
    let mut elapsed = std::time::Duration::ZERO;
    for i in 0..edits {
        rekey(&mut a, 7, &format!("edit{i}"));
        if i != 0 {
            match change {
                Change::Edit => (),
                Change::Environment => a.projects.get_mut("app").unwrap().hash = format!("env{i}"),
                Change::Foreign => {
                    store
                        .other
                        .execute(
                            "INSERT OR REPLACE INTO meta VALUES ('other',?1)",
                            [i.to_string()],
                        )
                        .unwrap();
                }
                Change::Reopen => forget(),
                Change::LastWalk => {
                    store.db.execute("INSERT INTO test_file_imports SELECT project,path,'lost','old',imports,1
                        FROM test_file_imports WHERE path='t7' LIMIT 1", []).unwrap();
                }
                Change::Withdrawal => {
                    store
                        .db
                        .execute(
                            "UPDATE test_file_keys SET key=NULL WHERE worktree_id='a'",
                            [],
                        )
                        .unwrap();
                }
            }
        }
        let tx = store.db.transaction().unwrap();
        a.replace_tracked(&tx).unwrap();
        LOOKED.take();
        pages(&tx);
        let start = Instant::now();
        a.sweep_all(&tx).unwrap();
        elapsed += start.elapsed();
        let (reads, misses_now) = pages(&tx);
        requests += reads;
        misses += misses_now;
        let (whole, loose) = LOOKED.take();
        passes += usize::from(whole > 0);
        rows += whole;
        files += loose;
        tx.commit().unwrap();
    }
    eprintln!(
        "{change:?}: {edits} edits, {passes} whole passes, {rows} walks read, {files} loose files, {requests} page requests ({misses} misses), {elapsed:?}"
    );
    passes
}

#[test]
fn a_whole_pass_is_not_due_again_within_ten_minutes() {
    use Change::*;
    let counts = [Edit, Environment, Foreign, Reopen, LastWalk, Withdrawal]
        .map(|change| edits(50, 9, change, 20));
    let _ = edits(50,9,Withdrawal,2);
    assert_eq!(counts, [1; 6]);
}
