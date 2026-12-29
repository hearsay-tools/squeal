use rusqlite::{Connection,TransactionBehavior,OpenFlags};
fn clock() -> (u64, f64, Instant) {
 let io = fs::read_to_string("/proc/self/io").unwrap();
 let reads=io.lines().find(|l|l.starts_with("syscr:")).unwrap()[7..].parse().unwrap();
 let cpu=rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
 (reads,cpu.tv_sec as f64 + cpu.tv_nsec as f64/1e9,Instant::now())
}
fn cost(t:(u64,f64,Instant))->String {
 let (r,c,now)=clock();format!("reads={} cpu={:.4} wall={:.4}",r-t.0,c-t.1,(now-t.2).as_secs_f64())
}
fn scalar(db:&Connection,s:&str)->i64 {db.query_row(s,[],|r|r.get(0)).unwrap()}
fn sweep(db:&mut Connection,path:&str,cut:i64){
 let start=clock();
 for rule in [&RESULTS]{
 let prior=db.total_changes();let mut last=None; let mut rows=ROWS; let mut holds=vec![]; let mut writes=0; let mut wcpu=0.;let mut maxbody=Duration::ZERO;let mut nkeys=0; let t=clock();
 loop {
 let [mut keys,due]={
 let mut r=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();let tx=r.transaction().unwrap();
 let found=rule.page(&tx,last.as_ref(),cut,PAGE).unwrap();tx.commit().unwrap();found};
 nkeys+=keys.len(); let mut from=0;
 while from<due.len(){let w=clock();let tx=db.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
 from+=rule.take(&tx,&due[from..],cut,rows).unwrap().0;maxbody=maxbody.max(w.2.elapsed());tx.commit().unwrap();let (r,c,end)=clock();writes+=r-w.0;wcpu+=c-w.1;holds.push(end-w.2);rows=most(rows,end-w.2);}
 last=keys.pop();if last.is_none(){break;}
 }
 holds.sort();println!("rule {} keys={} removed={} {} write_reads={} write_cpu={:.4} transactions={} p99={:?} max={:?} maxbody={:?}",rule.table,nkeys,db.total_changes()-prior,cost(t),writes,wcpu,holds.len(),holds.get(holds.len()*99/100),holds.last(),maxbody);
 }
 println!("sweep {}",cost(start));
}
fn used(db:&Connection) -> i64 {scalar(db,"SELECT (page_count-freelist_count)*page_size FROM pragma_page_count,pragma_freelist_count,pragma_page_size")}
fn cap(db:&mut Connection,path:&str,cap:i64){
 let start=clock(); let mut holds=vec![]; let mut maxbody=Duration::ZERO;let mut pages=0;
 let mut cursor=(i64::MIN,i64::MIN);
 'scan: loop {
 let (last,due)={let mut r=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();let tx=r.transaction().unwrap();
 let found=size::page(&tx,UNPROTECTED,cursor,PAGE).unwrap();tx.commit().unwrap();found};
 let Some(next)=last else {break};cursor=next; pages+=1;
 let mut from=0;
 while from<due.len(){let w=Instant::now();let tx=db.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
 let (n,met)=size::take(&tx,UNPROTECTED,&due[from..],cap,&HashSet::new()).unwrap();maxbody=maxbody.max(w.elapsed());tx.commit().unwrap();holds.push(w.elapsed());from+=n;
 if met {break 'scan}
 }
 }
 holds.sort();println!("cap {} target={cap} used={} removed={} pages={pages} transactions={} p99={:?} max={:?} maxbody={:?}",cost(start),used(db),db.total_changes(),holds.len(),holds.get(holds.len()*99/100),holds.last(),maxbody);
 assert!(used(db)<=cap);
}
fn vacuum(db:&mut Connection){
 let mut free=scalar(db,"PRAGMA freelist_count");let before=free;let start=clock();let mut holds=vec![];let mut maxbody=Duration::ZERO;
 while free>0 {let w=Instant::now();let tx=db.transaction_with_behavior(TransactionBehavior::Immediate).unwrap(); let left=size::vacuum_step(&tx).unwrap();maxbody=maxbody.max(w.elapsed());tx.commit().unwrap();holds.push(w.elapsed());assert!(left<free);free=left;}
 holds.sort();println!("vacuum {} before={before} left={free} transactions={} p99={:?} max={:?} maxbody={:?}",cost(start),holds.len(),holds.get(holds.len()*99/100),holds.last(),maxbody);
}
#[test]
#[ignore]
fn probe_aging(){
 for n in 1..=3 {
 let mut target=0;
 for variant in ["age","cap"]{
 let path=format!("/tmp/aged-{variant}-{n}.db");fs::copy("/tmp/seed.db",&path).unwrap();let mut db=Connection::open(&path).unwrap();db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864; PRAGMA foreign_keys=ON; PRAGMA cache_size=-2000").unwrap();
 println!("variant={variant} n={n} db pages={} cache={} rows={} indexes={}",scalar(&db,"PRAGMA page_count"),scalar(&db,"PRAGMA cache_size"),scalar(&db,"SELECT count(*) FROM results"),scalar(&db,"SELECT count(*) FROM pragma_index_list('results')"));
 if variant=="age" {sweep(&mut db,&path,6600);target=used(&db);assert_eq!(scalar(&db,"SELECT count(*) FROM results"),268000);} else {cap(&mut db,&path,target);}
 vacuum(&mut db);
 }
 }
}
