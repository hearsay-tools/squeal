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
 for rule in [&RESULTS,&TEXTS,&RUNS,&CHECKPOINTS,&CHECKS,&IMPORTS]{
 let prior=db.total_changes();let mut last=None; let mut rows=ROWS; let mut holds=vec![]; let mut writes=0; let mut wcpu=0.;let mut maxbody=Duration::ZERO;let mut nkeys=0; let t=clock();
 loop {
 let [mut keys,due]={
 let mut r=Connection::open_with_flags(path,OpenFlags::SQLITE_OPEN_READ_ONLY).unwrap();let tx=r.transaction().unwrap();
 let found=rule.page(&tx,last.as_ref(),cut,PAGE).unwrap();tx.commit().unwrap();found};
 nkeys+=keys.len(); let mut from=0;
 while from<due.len(){let w=clock();let tx=db.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
 from+=rule.take(&tx,&due[from..],cut,rows).unwrap();maxbody=maxbody.max(w.2.elapsed());tx.commit().unwrap();let (r,c,end)=clock();writes+=r-w.0;wcpu+=c-w.1;holds.push(end-w.2);rows=most(rows,end-w.2);}
 last=keys.pop();if last.is_none(){break;}
 }
 holds.sort();println!("rule {} keys={} removed={} {} write_reads={} write_cpu={:.4} transactions={} p99={:?} max={:?} maxbody={:?}",rule.table,nkeys,db.total_changes()-prior,cost(t),writes,wcpu,holds.len(),holds.get(holds.len()*99/100),holds.last(),maxbody);
 }
 println!("sweep {}",cost(start));
}
#[test]
#[ignore]
fn probe_aging(){
 let variant=std::env::var("VARIANT").unwrap();
 for n in 1..=3 {
 let path=format!("/tmp/aged-{variant}-{n}.db");fs::copy("/tmp/seed.db",&path).unwrap();let mut db=Connection::open(&path).unwrap();db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864; PRAGMA foreign_keys=ON").unwrap();
 db.execute_batch("PRAGMA cache_size=-2000").unwrap();
 println!("variant={variant} n={n} db pages={} cache={} rows={} indexes={}",scalar(&db,"PRAGMA page_count"),scalar(&db,"PRAGMA cache_size"),scalar(&db,"SELECT count(*) FROM results"),scalar(&db,"SELECT count(*) FROM pragma_index_list('results')"));
 sweep(&mut db,&path,6600);
 assert_eq!(scalar(&db,"SELECT count(*) FROM results"),268000);
 }
}
