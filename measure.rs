#[cfg(test)]
#[test]
#[ignore]
fn probe_touch(){
use rusqlite::{Connection,TransactionBehavior};
use std::time::Instant;
fn cpu() -> f64 {
 let t=rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);
 t.tv_sec as f64 + t.tv_nsec as f64/1e9
}
let mut db=Connection::open("/tmp/seed.db").unwrap();db.execute_batch("PRAGMA synchronous=NORMAL; PRAGMA journal_size_limit=67108864; PRAGMA foreign_keys=ON; PRAGMA cache_size=-2000").unwrap();
let keys: Vec<(String,String)>=db.prepare("SELECT DISTINCT key,run_id FROM results ORDER BY rowid LIMIT 2600").unwrap().query_map([],|r|Ok((r.get(0)?,r.get(1)?))).unwrap().map(|r|r.unwrap()).collect();
assert_eq!(keys.len(),2600);
for n in 1..=3 {
 let before=db.total_changes();let c=cpu();let wall=Instant::now();let mut steps=0;let mut body=0.;let mut first=0.;let mut firstbody=0.;
 for i in 0..10 {
 let at=1700000000000i64+n*4000000+i;
 let tx=db.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();
 let mut touch=tx.prepare(TOUCH).unwrap();let start=Instant::now();
 for (key,run) in &keys {touch.execute(params![at,key,run,at-3600000]).unwrap();}
 body+=start.elapsed().as_secs_f64();steps+=touch.get_status(rusqlite::StatementStatus::VmStep);drop(touch);tx.commit().unwrap();
 if i==0 {first=cpu()-c;firstbody=body;}
 }
 println!("touch round={n} changed={} cpu={} wall={} body={} firstcpu={} firstbody={} steps={}",db.total_changes()-before,cpu()-c,wall.elapsed().as_secs_f64(),body,first,firstbody,steps);assert_eq!(db.total_changes()-before,52000);
}
}
