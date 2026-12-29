from pathlib import Path
import subprocess,os
R=Path.cwd();T=Path('/tmp/review1131-aging');(T/'src').mkdir(parents=True,exist_ok=True)
# The candidate rule implementation is included unchanged. The small driver
# repeats its read/commit sequence without the cleaner's deliberate rests.
(T/'Cargo.toml').write_text(f'''[package]
name="review1131-aging"
version="0.0.0"
edition="2024"
[dependencies]
rusqlite={{version="0.44",features=["bundled"]}}
rustix={{version="1",features=["time"]}}
squeal-json={{path="{R}/rust/crates/squeal-json"}}
squeal-store={{path="{R}/rust/crates/squeal-store"}}
''')
src=r'''
mod service {
 pub mod removal {pub const HOLD:std::time::Duration=std::time::Duration::from_millis(50);}
 pub mod aging {
  #[path="RULES"] mod rules;
  use rules::*;
  use rusqlite::{Connection,TransactionBehavior};use std::time::{Instant,Duration};
  pub fn run() {
   let path="/tmp/review1131-aged.sqlite";
   let mut db=Connection::open(path).unwrap();
   let schema=std::fs::read_to_string("SCHEMA").unwrap();
   let schema=schema.split("-- database: store.sqlite").nth(1).unwrap().split("-- database:").next().unwrap();
   db.execute_batch(schema).unwrap();
   db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;").unwrap();
   db.execute_batch("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<1320) INSERT INTO checks SELECT i,'test','p','x'||i,'x'||i,NULL,NULL,NULL,0,1 FROM n;
    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<=6600) INSERT INTO runs SELECT 'r'||i,'gone',1,'[]',NULL,'',1,1,'completed' FROM n;
    WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM n WHERE i<132000) INSERT INTO results SELECT (i%1320)+1,'key'||(i/20),'pass',1,NULL,NULL,NULL,NULL,NULL,'gone',1,NULL,0,'r'||(i/20+1),1,1 FROM n;").unwrap();
   for pass in 0..2 {
    let t=Instant::now();let c=rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);let cpu=c.tv_sec as f64+c.tv_nsec as f64/1e9;
    let mut total=0;let mut maxhold=Duration::ZERO;let mut logs=0;
    for rule in [&RESULTS,&TEXTS,&RUNS,&CHECKPOINTS,&CHECKS,&IMPORTS] {
     let mut last=None;
     loop {
      let [mut keys,due]=rule.page(&db.transaction().unwrap(),last.as_ref(),6600,512).unwrap();let mut from=0;
      while from<due.len(){let t=Instant::now();let tx=db.transaction_with_behavior(TransactionBehavior::Immediate).unwrap();let (done,removed)=rule.take(&tx,&due[from..],6600,256).unwrap();from+=done;logs+=removed.len();tx.commit().unwrap();maxhold=maxhold.max(t.elapsed());total+=1;}
      last=keys.pop();if last.is_none(){break;}
     }
    }
    let c=rustix::time::clock_gettime(rustix::time::ClockId::ProcessCPUTime);let cpu=c.tv_sec as f64+c.tv_nsec as f64/1e9-cpu;
    println!("RAW aging pass={pass} seed_results=132000 cpu={cpu:.6} wall={:.6} writes={total} max_hold_ms={:.3} removed_logs={logs}",t.elapsed().as_secs_f64(),maxhold.as_secs_f64()*1000.);
   }
  }
 }
}
fn main(){service::aging::run();}
'''.replace('RULES',str(R/'rust/crates/squeal-daemon/src/service/cleaner/aging/rules.rs')).replace('SCHEMA',str(R/'test/contracts/store/schema.sql'))
(T/'src/main.rs').write_text(src)
subprocess.run(['cargo','run','--manifest-path',str(T/'Cargo.toml'),'-j','6'],check=True,timeout=600)
