use std::{collections::HashMap,env,fs,path::Path,time::Instant};
use rusqlite::{Connection,TransactionBehavior::Immediate};
use squeal_ci::transfer::{self,Upload,Proofs,Rekeying,ImportOptions};
use squeal_store::repos::TestFileRef;
fn main(){
 let a=env::args().skip(1).collect::<Vec<_>>();
 let (mode,path,source,bundle,change)=(&a[0],&a[1],&a[2],&a[3],&a[4]);
 let b=squeal_ci::codec::read_bundle_limited(&fs::read(bundle).unwrap(),512*1024*1024).unwrap();
 let files=b["testFiles"].as_array().unwrap();
 let mut blobs=HashMap::from([("runtime.js".to_string(),"a".repeat(40))]);
 let mut lists=HashMap::new();
 for f in files {
  let p=f["path"].as_str().unwrap(); let proj=f["project"].as_str().unwrap();
  blobs.insert(p.to_owned(),"b".repeat(40));
  lists.insert(TestFileRef::new(proj,p),vec![p.to_owned()]);
 }
 let mut here=Rekeying::new("w",Path::new("."),if change=="foreign"{None}else{Some(&blobs)});
 if mode=="cli" || mode=="dry" {
  let opts=ImportOptions{import_id:"imp",file_hash:"hash",now:100,dry_run:mode=="dry"};
  let counts=transfer::import_at(Path::new(path),&b,opts,&here).unwrap();
  println!("{counts:?}");return
 }
 here.closures=Some(&lists);
 let u=Upload::new(b,"hash".into(),"imp".into(),100).unwrap();
 let mut db=Connection::open(path).unwrap();
 db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=NORMAL;").unwrap();
 let mut rd=Connection::open(path).unwrap();
 let mut peer=Connection::open(path).unwrap();
 if mode=="perf" {
  println!("sqlite={} states={} files={}",rusqlite::version(),db.query_row("SELECT count(*) FROM known_states",[],|r|r.get::<_,i64>(0)).unwrap(),lists.len());
  let code=fs::read_to_string(source).unwrap();
  #[cfg(base)] let plans=vec![code.split("\"SELECT DISTINCT c.project,c.test_path FROM known_states s").nth(1).map(|s|format!("SELECT DISTINCT c.project,c.test_path FROM known_states s{}",s.split('"').next().unwrap())).unwrap()];
  #[cfg(not(base))] let plans={let x=code.split("const CURRENT: &str = \"").nth(1).unwrap().split('"').next().unwrap();vec![format!("WITH RECURSIVE w(id){}",code.split("\"WITH RECURSIVE w(id)").nth(1).unwrap().split('"').next().unwrap()),format!("{x} AND c.test_path=?3)"),format!("{x})")]};
  for sql in plans {
   let mut stmt=db.prepare(&format!("EXPLAIN QUERY PLAN {sql}")).unwrap();
   let mut rows=stmt.raw_query();let mut plan=vec![];
   while let Some(row)=rows.next().unwrap(){plan.push(row.get::<_,String>(3).unwrap())}
   println!("EQP {}",plan.join("; "));
  }
 }
 let mut cache=Proofs::default();
 let mut steps=0;
 let mut read_times=vec![]; let mut lock_times=vec![];
 loop {
  steps+=1;
  let tx=rd.transaction().unwrap(); let start=Instant::now();
  #[cfg(base)] let mut protected=transfer::current_files(&tx).unwrap();
  #[cfg(not(base))] let mut protected=u.protected(&tx).unwrap();
  let read=start.elapsed().as_micros();
  let maps=u.prepare(&tx,&protected).unwrap();tx.commit().unwrap();
  if steps==1 && change.ends_with(".sql") {
   let tx=peer.transaction_with_behavior(Immediate).unwrap();
   tx.execute_batch(&fs::read_to_string(change).unwrap()).unwrap();tx.commit().unwrap();
  }
  let tx=db.transaction_with_behavior(Immediate).unwrap();let start=Instant::now();
  if mode=="fault" {
    // Deliberately pass the new evidence beside maps planned before the failure.
    #[cfg(base)] {protected=transfer::current_files(&tx).unwrap();}
    #[cfg(not(base))] {protected=u.protected(&tx).unwrap();}
  }
  let writes=tx.total_changes();let accepted=u.begin(&tx,&protected,&maps).unwrap();
  if !accepted {assert_eq!(tx.total_changes(),writes);tx.rollback().unwrap();assert!(steps<3);continue}
  if mode=="perf" {
   tx.rollback().unwrap();lock_times.push(start.elapsed().as_micros());read_times.push(read);
   if steps<5 {continue}
   println!("microseconds reader={read_times:?} writer={lock_times:?}");return
  }
  tx.commit().unwrap();break
 }
 for batch in u.batches(){
  let tx=rd.transaction().unwrap(); let proof=Upload::prove(&mut cache,&tx,&batch,&here).unwrap();tx.commit().unwrap();
  for (part,proof) in Upload::writes(&batch,proof){
    let tx=db.transaction_with_behavior(Immediate).unwrap();
    u.write(&tx,&part,&here,proof).unwrap();tx.commit().unwrap();
  }
 }
 let tx=db.transaction_with_behavior(Immediate).unwrap(); u.finish(&tx).unwrap(); tx.commit().unwrap();
 println!("steps={steps}");
}
