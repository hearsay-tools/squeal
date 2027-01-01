#[path = "ALLOCATOR_PATH"] mod allocator;
install_daemon_allocator!();
use rusqlite::{Connection, ErrorCode, ffi, params};
use std::{sync::{Arc, Barrier}, thread, time::{Duration,Instant}};
fn next(s: &mut u64) -> usize {
    *s ^= *s << 13; *s ^= *s >> 7; *s ^= *s << 17; *s as usize
}
fn main() {
    allocator::for_sqlite().unwrap();
    let debug = unsafe { tikv_jemalloc_ctl::raw::read::<bool>(b"config.debug\0") }.unwrap();
    println!("SQLite {} jemalloc debug={debug} {:?}",rusqlite::version(),allocator::controls());
    assert_eq!(debug,cfg!(feature="checked"));
    let b = Arc::new(Barrier::new(8));
    let workers: Vec<_> = (0..8).map(|id| {
        let b = b.clone();
        thread::spawn(move || {
            let file = std::env::temp_dir().join(format!("stress-{debug}-{id}.db"));
            let db = Connection::open(&file).unwrap();
            db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL; CREATE TABLE t(k INTEGER PRIMARY KEY, s TEXT, b BLOB)").unwrap();
            let mut rng = 0x7d578ddadd2a4f01 ^ id;
            let mut model = std::collections::BTreeMap::new();
            let (mut steps,mut errors,mut vacuum,mut large,mut interrupts)=(0,0,0,0,0);
            b.wait();
            let start=Instant::now();
            while start.elapsed()<Duration::from_secs(181) {
                let k = (next(&mut rng)%48) as i64;
                match next(&mut rng)%100 {
                    0..=59 => {
                        let len=if steps==0 || next(&mut rng)%80==0 {large+=1; 1048576} else {1+next(&mut rng)%8192};
                        let s=format!("{steps}λ🦀{}", "z".repeat(len));
                        let blob=vec![next(&mut rng) as u8;len+5];
                        db.execute_batch("SAVEPOINT s").unwrap();
                        db.execute("INSERT OR REPLACE INTO t VALUES (?,?,?)",params![k,s,blob]).unwrap();
                        if next(&mut rng)%4==0 { db.execute_batch("ROLLBACK TO s").unwrap(); }
                        else { model.insert(k,(s,blob)); }
                        db.execute_batch("RELEASE s").unwrap();
                    }
                    60..=78 => {db.execute("DELETE FROM t WHERE k=?",[k]).unwrap();model.remove(&k);}
                    79..=88 => {let e=db.execute_batch("SELECT nonexistent FROM t").unwrap_err(); assert!(matches!(&e,rusqlite::Error::SqlInputError{error, msg,..} if error.code==ErrorCode::Unknown && msg.contains("no such column: nonexistent")),"{e:?}"); errors+=1;}
                    89 => {db.execute_batch("VACUUM").unwrap(); vacuum+=1;}
                    90 => {
                        let h=db.get_interrupt_handle();
                        let t=thread::spawn(move||{thread::sleep(Duration::from_millis(2)); h.interrupt()});
                        let r=db.query_row("WITH RECURSIVE n(i) AS (VALUES(0) UNION ALL SELECT i+1 FROM n WHERE i<500000) SELECT sum(i) FROM n",[], |r|r.get::<_,i64>(0));
                        t.join().unwrap();
                        match r { Err(e)=>{assert_eq!(e.sqlite_error_code(),Some(ErrorCode::OperationInterrupted));interrupts+=1;},Ok(n)=>assert_eq!(n,125000250000) }
                    }
                    91 => db.execute_batch("PRAGMA shrink_memory").unwrap(),
                    _ => assert_eq!(db.query_row("SELECT count(*) FROM t",[],|r|r.get::<_,i64>(0)).unwrap(),model.len() as i64),
                }
                steps+=1;
            }
            b.wait();
            if id==0 {unsafe {
                let p=ffi::sqlite3_malloc(16001).cast::<u8>(); assert!(!p.is_null());
                let size=ffi::sqlite3_msize(p.cast()) as usize; assert!(size>=16001);
                p.write_bytes(0xb7,size);
                let mut prev=libc::rlimit{rlim_cur:0,rlim_max:0};
                assert_eq!(libc::getrlimit(libc::RLIMIT_AS,&mut prev),0);
                let low=libc::rlimit{rlim_cur:600<<20,rlim_max:prev.rlim_max};
                assert_eq!(libc::setrlimit(libc::RLIMIT_AS,&low),0);
                let q=ffi::sqlite3_realloc(p.cast(),900000000);
                let r=db.query_row("SELECT length(CAST(zeroblob(900000000) AS TEXT))",[],|r|r.get::<_,i64>(0));
                assert_eq!(libc::setrlimit(libc::RLIMIT_AS,&prev),0);
                assert!(q.is_null());assert!(std::slice::from_raw_parts(p,size).iter().all(|x|*x==0xb7));
                assert!(ffi::sqlite3_realloc(p.cast(),0).is_null());
                assert_eq!(r.unwrap_err().sqlite_error_code(),Some(ErrorCode::OutOfMemory));
                assert_eq!(db.query_row("SELECT count(*) FROM t",[],|r|r.get::<_,i64>(0)).unwrap(),model.len() as i64);
                println!("RLIMIT_AS=600MiB, failed grow kept all {size} bytes, zero realloc, SQLITE_NOMEM and reuse OK");
                allocator::purge().unwrap();
            }}
            b.wait();
            drop(db);
            let db=Connection::open(file).unwrap();
            let checks=db.prepare("PRAGMA integrity_check").unwrap().query_map([],|r|r.get::<_,String>(0)).unwrap().collect::<Result<Vec<_>,_>>().unwrap();
            assert_eq!(checks,["ok"]);
            let mut q=db.prepare("SELECT k,s,b FROM t ORDER BY k").unwrap();let mut rows=q.query([]).unwrap();
            for (k,(s,blob)) in model {let row=rows.next().unwrap().unwrap();assert_eq!(row.get::<_,i64>(0).unwrap(),k);assert!(row.get::<_,String>(1).unwrap()==s);assert!(row.get::<_,Vec<u8>>(2).unwrap()==blob);}
            assert!(rows.next().unwrap().is_none());
            println!("{id} {steps} steps {errors} errors {vacuum} vacuums {large} large pairs {interrupts} interrupts integrity+model OK");
            assert!(errors>0&&vacuum>0&&large>0&&interrupts>0);
        })
    }).collect();
    for t in workers {t.join().unwrap();}
}
