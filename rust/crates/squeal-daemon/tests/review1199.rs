
#![allow(dead_code, unsafe_code)]
use crate::review_engine::journal::*;
use crate::{journal::queue::Request, registration::notes, writer::{Job,Priority,Effect}};
use squeal_engine::assembly::{WorktreeEngine,Seed};
use squeal_store::StoreKind;
use std::{fs,path::{Path,PathBuf},time::{Duration,Instant},collections::BTreeMap};
use std::sync::atomic::{AtomicBool,AtomicU64,Ordering};
const N:usize=6;
fn code(n:usize, value:usize)->String { format!("import test from 'node:test'; import assert from 'node:assert/strict'; import value from './m{n}.cjs'; test('value',()=>assert.equal(value,{value}));") }
fn policy()->String { format!(r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"nodeTest":[{{"name":"app","node":"{}","include":["**/*.test.mjs"]}}],"coverage":{{"enabled":false}}}}"#,std::env::var("SQUEAL_PEER_NODE").unwrap()) }
fn fixture()->Repo { Repo::init(|root| {
 fs::write(root.join("squeal.config.json"),policy()).unwrap();
 fs::write(root.join(".gitignore"),"node_modules/\n.hidden/\n").unwrap();
 fs::create_dir(root.join("node_modules")).unwrap(); fs::create_dir(root.join(".hidden")).unwrap();
 for n in 0..N { fs::write(root.join(format!("m{n}.cjs")),"module.exports = 1;").unwrap(); fs::write(root.join(format!("{n}.test.mjs")),code(n,1)).unwrap(); }
}) }
fn settled(j:&mut crate::journal::Journal) { drive_at(j,1_000_000,|j| j.engine().control().ready && j.engine().status().files.len()==N && j.engine().status().files.iter().all(|f| f.current)); }
fn compare(repo:&Repo,root:&Path,j:&crate::journal::Journal,label:&str) {
 let mut reg=repo.registration(root,label); reg.incarnation=format!("cold-{label}");
 let mut cold=WorktreeEngine::start(reg,Seed::default(),0).unwrap(); cold.hold_until(Some(u64::MAX));
 let start=Instant::now();
 loop {
  assert!(start.elapsed()<Duration::from_secs(30),"cold {label}: {:?}",cold.status());
  cold.step(1_000_000,1000).unwrap();
  assert!(cold.control().problem.is_none(),"cold {label}: {:?}",cold.status());
  if let Some((token,_))=cold.pending(){ cold.ack(token).unwrap(); }
  if cold.control().ready { break; }
  std::thread::sleep(Duration::from_millis(2));
 }
 let keys:std::collections::HashMap<_,_>=cold.status().files.into_iter().map(|f|(f.file,f.key)).collect();
 for f in j.engine().status().files { if f.current { assert_eq!(Some(&f.key),keys.get(&f.file),"WRONG_PASS {label} {:?}",f.file); } }
 cold.shutdown().unwrap();
 // Independent durable oracle. Reclassification on the copy cannot perturb
 // the writer's verified epoch in the source database.
 let tmp=tempfile::tempdir().unwrap(); let copy=tmp.path().canonicalize().unwrap().join("oracle.sqlite");
 repo.fault_db().execute("VACUUM INTO ?",[copy.to_str().unwrap()]).unwrap();
 let mut db=rusqlite::Connection::open(copy).unwrap(); let tx=db.transaction().unwrap();
 let states=|tx:&rusqlite::Transaction<'_>|->rusqlite::Result<BTreeMap<i64,(String,Option<String>)>> {
  let mut q=tx.prepare("SELECT check_id,validity,pending_phase FROM known_states WHERE worktree_id=?")?;
  q.query_map([j.engine().worktree()],|r|Ok((r.get(0)?,(r.get(1)?,r.get(2)?))))?.collect()
 };
 let mut q=tx.prepare("SELECT DISTINCT k.project,k.path,k.key FROM known_states s JOIN checks c ON c.id=s.check_id JOIN test_file_keys k ON k.worktree_id=s.worktree_id AND k.project=c.project AND k.path=c.test_path WHERE s.worktree_id=? AND s.validity='current'").unwrap();
 let durable:Vec<(String,String,Option<String>)>=q.query_map([j.engine().worktree()],|r|Ok((r.get(0)?,r.get(1)?,r.get(2)?))).unwrap().collect::<Result<_,_>>().unwrap();
 for (project,path,key) in durable {let file=squeal_store::repos::TestFileRef::new(project,path); assert_eq!(key.as_ref(),keys.get(&file),"DURABLE_COLD_WRONG_PASS {label} {file:?}");}
 drop(q);
 let kept=states(&tx).unwrap(); crate::results::reclassify(&tx,j.engine().worktree(),&[]).unwrap(); let whole=states(&tx).unwrap();
 for (id,state) in kept { if state.0=="current" {assert_eq!(state,whole[&id],"DURABLE_WRONG_PASS {label} {id}");} }
 tx.rollback().unwrap();
}
fn proof(writer:&crate::writer::Writer,id:&str)->bool {
 Request::new(Job::journal(id.to_owned(),Priority::Ledger,|_,v|Ok((v,Effect::Unchanged)))).wait(writer).unwrap()
}
fn noted(repo:&Repo,id:&str,key:String,value:String) {Request::new(notes::remote(id,key,value)).wait(&repo.writer).unwrap();}
#[test]
#[ignore="review probe: GitHub only"]
fn wrong_pass_random_interleavings() {
 let seed=std::env::var("REVIEW_SEED").unwrap_or("1199".into()).parse().unwrap(); let mut rng=crate::random::Random::seeded(seed);
 let mut repo=fixture();
 let roots=[repo.root.clone(),repo.root.parent().unwrap().join("peer1"),repo.root.parent().unwrap().join("peer2")];
 for root in &roots[1..] {crate::common::git(&repo.root,&["worktree","add","-qd",root.to_str().unwrap()]);fs::create_dir(root.join("node_modules")).unwrap();fs::create_dir(root.join(".hidden")).unwrap();}
 let mut js:Vec<Option<crate::journal::Journal>>=vec![Some(repo.at(&roots[0],"start")),None,None]; settled(js[0].as_mut().unwrap());
 let mut counts=[0usize;19];
 for step in 0..120 {
  let op=if step<4 {15+step} else {rng.below(counts.len())}; counts[op]+=1;
  let at=if op<5 {0} else {rng.below(3)};
  match op {
   0|1|2|3|4 => {
    let n=rng.below(N);let (name,text)=match op {
     0=>(format!("{n}.test.mjs"),format!("{}\n// edit {seed}/{step}",code(n,1))),
     1=>(format!("m{n}.cjs"),format!("module.exports = {};",2+step)),
     2=>("squeal.config.json".into(),format!("{}\n{}",policy()," ".repeat(step+1))),
     3=>("pnpm-lock.yaml".into(),format!("lockfileVersion: '9.0'\n# {step}")),
     _=>(".hidden/output".into(),format!("ignored {step}"))};
    fs::write(roots[at].join(&name),text).unwrap();
    let j=js[at].as_mut().unwrap(); j.sync_shared().unwrap();
    if !j.engine_mut().confirm_inputs(1000).unwrap(){commit(j);}
   },
   5|6 => {let id=js[0].as_ref().unwrap().engine().worktree().to_owned();
    noted(&repo,&id,format!("{}:{id}",["remote-summary","remote-pool","remote-machine"][rng.below(3)]),if op==5 {format!("status {step}")}else{String::new()});
   },
   7 => {let id=js[0].as_ref().unwrap().engine().worktree().to_owned();noted(&repo,&id,format!("other:{step}"),"unknown".into());assert!(!proof(&repo.writer,&id),"unknown write retained proof");},
   8 => {let db=repo.scratch.database(StoreKind::Main).unwrap();
    let status=std::process::Command::new("python3").args(["-c","import sqlite3,sys; c=sqlite3.connect(sys.argv[1]); c.execute(\"INSERT OR REPLACE INTO meta VALUES('review-outside',?)\",(sys.argv[2],)); c.commit()",db.to_str().unwrap(),&step.to_string()]).status().unwrap();assert!(status.success());
    let id=js[0].as_ref().unwrap().engine().worktree().to_owned();assert!(!proof(&repo.writer,&id),"external write retained proof");
   },
   9 => {let at=1+rng.below(2);if let Some(j)=js[at].take(){j.retire().unwrap();}else{js[at]=Some(repo.at(&roots[at],&format!("join-{step}")));}},
   10 => {for j in &mut js[1..]{if let Some(j)=j.take(){j.retire().unwrap();}}
    let (a,b)=std::thread::scope(|s|{let a=s.spawn(||repo.at(&roots[1],&format!("both-a-{step}")));let b=s.spawn(||repo.at(&roots[2],&format!("both-b-{step}")));(a.join().unwrap(),b.join().unwrap())});js[1]=Some(a);js[2]=Some(b);
   },
   11 => {let at=1+rng.below(2);if let Some(j)=js[at].take(){j.retire().unwrap();}
    crate::common::git(&repo.root,&["worktree","remove","--force",roots[at].to_str().unwrap()]);
    crate::common::git(&repo.root,&["worktree","add","-qd",roots[at].to_str().unwrap()]);
    fs::create_dir(roots[at].join("node_modules")).unwrap();fs::create_dir(roots[at].join(".hidden")).unwrap();
    fs::write(roots[at].join("m0.cjs"),format!("module.exports = {};",step+3)).unwrap();js[at]=Some(repo.at(&roots[at],&format!("rejoin-{step}")));
   },
   12 => {for j in &mut js {if let Some(j)=j.take(){j.retire().unwrap();}}
    repo=repo.review_restart();js[0]=Some(repo.at(&roots[0],&format!("restart-{step}")));assert!(!proof(&repo.writer,js[0].as_ref().unwrap().engine().worktree()));
   },
   13 => {let at=1+rng.below(2);if let Some(j)=js[at].take(){j.retire().unwrap();}
    // Commit alternate content, switch back, then switch HEAD while registration joins.
    let original=std::process::Command::new("git").args(["rev-parse","HEAD"]).current_dir(&roots[at]).output().unwrap();let original=String::from_utf8(original.stdout).unwrap();
    fs::write(roots[at].join("m1.cjs"),format!("module.exports={};",step+7)).unwrap();crate::common::git(&roots[at],&["add","m1.cjs"]);crate::common::git(&roots[at],&["commit","-qm","alternate"]);
    let alternate=std::process::Command::new("git").args(["rev-parse","HEAD"]).current_dir(&roots[at]).output().unwrap();let alternate=String::from_utf8(alternate.stdout).unwrap();
    crate::common::git(&roots[at],&["checkout","-qf",original.trim()]);
    let j=std::thread::scope(|s|{let join=s.spawn(||repo.at(&roots[at],&format!("switch-{step}")));crate::common::git(&roots[at],&["checkout","-qf",alternate.trim()]);join.join().unwrap()});js[at]=Some(j);
   },
   15..=18 => {
    let id=js[0].as_ref().unwrap().engine().worktree().to_owned();
    let allowed=match op {15=>format!("commit-reports:{id}"),16|17=>format!("notes.{id}"),_=>format!("shared-refused:{id}")};
    let before=footprint(&repo,&allowed);let verified=proof(&repo.writer,&id);
    match op {
     15=>{Request::new(notes::commit_report(&id,format!(r#"{{"seen":"head{step}","reports":[{{"commit":"{step}"}}]}}"#))).wait(&repo.writer).unwrap();},
     16=>crate::registration::review_runner_notes(&repo,&id,step),
     17=>{for text in ["unread folder",""] {Request::new(crate::journal::review_linked(&id,text)).wait(&repo.writer).unwrap();}},
     _=>{for text in [format!("refused {step}"),String::new()] {noted(&repo,&id,allowed.clone(),text);}},
    }
    assert_eq!(before,footprint(&repo,&allowed),"DECLARED WRITER {op} touched a result/key/witness/inventory");
    assert_eq!(proof(&repo.writer,&id),verified,"DECLARED WRITER {op} lost verified proof");
    eprintln!("DECLARED WRITER op={op} step={step} exact single-meta-row footprint OK");
   },
   _ => {let id=js[0].as_ref().unwrap().engine().worktree().to_owned();Request::new(Job::new(id.clone(),Priority::Ledger,|tx|tx.execute("INSERT OR REPLACE INTO meta VALUES('review-arbitrary','1')",[]))).wait(&repo.writer).unwrap();assert!(!proof(&repo.writer,&id));},
  }
  for (i,j) in js.iter_mut().enumerate(){if let Some(j)=j {
   // First process withdrawal/discovery while all executions are held.
   j.engine_mut().hold_until(Some(u64::MAX)); drive_at(j,1_000_000,|j|j.engine().control().ready);
   compare(&repo,&roots[i],j,&format!("oracle-{seed}-{step}-{i}"));
   j.engine_mut().hold_until(None);settled(j);
  }}
  eprintln!("ORACLE seed={seed} step={step} op={op} roots={} OK",js.iter().flatten().count());
 }
 eprintln!("ORACLE COMPLETE seed={seed} steps=120 counts={counts:?}");for j in js.into_iter().flatten(){j.retire().unwrap();}
}

// Probe-only SQLite preupdate observer: counts value bytes, not WAL pages.
// This does not create triggers, change schemas or alter any job declaration.
static ACTIVE:AtomicBool=AtomicBool::new(false);
static ROWS:AtomicU64=AtomicU64::new(0);static BYTES:AtomicU64=AtomicU64::new(0);
unsafe extern "C" {
 fn sqlite3_preupdate_hook(db:*mut rusqlite::ffi::sqlite3,cb:Option<unsafe extern "C" fn(*mut std::ffi::c_void,*mut rusqlite::ffi::sqlite3,i32,*const std::ffi::c_char,*const std::ffi::c_char,i64,i64)>,ctx:*mut std::ffi::c_void)->*mut std::ffi::c_void;
 fn sqlite3_preupdate_count(db:*mut rusqlite::ffi::sqlite3)->i32;
 fn sqlite3_preupdate_new(db:*mut rusqlite::ffi::sqlite3,i:i32,out:*mut *mut rusqlite::ffi::sqlite3_value)->i32;
 fn sqlite3_preupdate_old(db:*mut rusqlite::ffi::sqlite3,i:i32,out:*mut *mut rusqlite::ffi::sqlite3_value)->i32;
}
unsafe extern "C" fn changed(_: *mut std::ffi::c_void,db:*mut rusqlite::ffi::sqlite3,op:i32,_:*const std::ffi::c_char,_:*const std::ffi::c_char,_:i64,_:i64) {
 if !ACTIVE.load(Ordering::Relaxed){return} let mut bytes=0;
 unsafe {for i in 0..sqlite3_preupdate_count(db) {let mut v=std::ptr::null_mut();let rc=if op==rusqlite::ffi::SQLITE_DELETE{sqlite3_preupdate_old(db,i,&mut v)}else{sqlite3_preupdate_new(db,i,&mut v)};assert_eq!(rc,0);
 bytes+=match rusqlite::ffi::sqlite3_value_type(v){rusqlite::ffi::SQLITE_NULL=>0,rusqlite::ffi::SQLITE_INTEGER|rusqlite::ffi::SQLITE_FLOAT=>8,_=>rusqlite::ffi::sqlite3_value_bytes(v) as u64};}}
 ROWS.fetch_add(1,Ordering::Relaxed);BYTES.fetch_add(bytes,Ordering::Relaxed);
}
pub(crate) fn attach(db:&rusqlite::Connection){unsafe{sqlite3_preupdate_hook(db.handle(),Some(changed),std::ptr::null_mut());}}
fn cpu()->f64 {let s=fs::read_to_string("/proc/self/stat").unwrap();let v:Vec<_>=s.rsplit_once(')').unwrap().1.split_whitespace().collect();(v[11].parse::<f64>().unwrap()+v[12].parse::<f64>().unwrap())/100.0}
fn steal()->u64 {fs::read_to_string("/proc/stat").unwrap().lines().next().unwrap().split_whitespace().nth(8).unwrap().parse().unwrap()}
#[test]
#[ignore="review measurement: Linux GitHub only"]
fn measurement_single_file_with_joined_worktrees(){
 let repo=Repo::init(|root|{fs::write(root.join("squeal.config.json"),policy()).unwrap();fs::write(root.join(".gitignore"),"node_modules/\n").unwrap();fs::create_dir(root.join("node_modules")).unwrap();
 for n in 0..80 {let text=(0..60).map(|k|format!("test('t{k}',()=>{{}});\n")).collect::<String>();fs::write(root.join(format!("{n}.test.mjs")),format!("import test from 'node:test';\n{text}")).unwrap();}});
 let mut own=repo.start("measure-own");drive_at(&mut own,1_000_000,|j|j.engine().control().ready&&j.engine().status().files.len()==80&&j.engine().status().files.iter().all(|f|f.current));
 let mut peers=vec![];for i in 0..4 {let root=repo.root.parent().unwrap().join(format!("measure-peer-{i}"));crate::common::git(&repo.root,&["worktree","add","-qd",root.to_str().unwrap()]);fs::create_dir(root.join("node_modules")).unwrap();peers.push(repo.at(&root,&format!("measure-{i}")));}
 let id=own.engine().worktree().to_owned();let verified=proof(&repo.writer,&id);
 let file=repo.root.join("1.test.mjs");let old=fs::read_to_string(&file).unwrap();fs::write(file,format!("{old}\n// edit")).unwrap();
 ROWS.store(0,Ordering::Relaxed);BYTES.store(0,Ordering::Relaxed);let steal0=steal();let cpu0=cpu();let wall=Instant::now();ACTIVE.store(true,Ordering::Relaxed);
 assert!(!own.engine_mut().confirm_inputs(1000).unwrap());commit(&mut own);
 ACTIVE.store(false,Ordering::Relaxed);let elapsed=wall.elapsed().as_secs_f64();let used=cpu()-cpu0;
 eprintln!("MEASURE verified={verified} rows={} logical_bytes={} cpu_s={used:.6} wall_s={elapsed:.6} steal_ticks={} files=80 checks=4800 peers=4",ROWS.load(Ordering::Relaxed),BYTES.load(Ordering::Relaxed),steal()-steal0);
 for peer in peers{peer.retire().unwrap();}own.retire().unwrap();
}

fn footprint(repo:&Repo,allowed:&str)->Vec<String> {
 repo.read(|tx|{
  let tables:Vec<String>=tx.prepare("SELECT name FROM sqlite_schema WHERE type='table' AND name NOT LIKE 'sqlite_%' ORDER BY name")?.query_map([],|r|r.get(0))?.collect::<rusqlite::Result<_>>()?;
  let mut output=vec![];
  for table in tables {
   let mut q=tx.prepare(&format!("SELECT * FROM \"{table}\""))?;
   let n=q.column_count();let mut rows=q.query([])?;
   while let Some(row)=rows.next()? {
    if table=="meta" && row.get_ref(0)?.as_str()?==allowed {continue}
    let values=(0..n).map(|i|row.get_ref(i).map(|v|format!("{v:?}"))).collect::<rusqlite::Result<Vec<_>>>()?;
    output.push(format!("{table}:{values:?}"));
   }
  }
  output.sort();Ok(output)
 })
}
