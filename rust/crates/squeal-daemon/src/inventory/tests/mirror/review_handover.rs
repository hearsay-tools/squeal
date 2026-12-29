//! Independent repair review, disposable branch only.
use super::*;
use super::review_1118::{puball,out};
use std::{process::{Command,Stdio},time::Duration};
fn trust(s:&Store,id:&str)->i64 {s.count(&format!("SELECT count(*) FROM test_file_keys k JOIN test_files t USING(project,path) LEFT JOIN test_file_keys p ON p.worktree_id=t.updated_by AND p.project=t.project AND p.path=t.path WHERE k.worktree_id='{id}' AND k.key IS NOT NULL AND (t.updated_by='{id}' OR p.key=k.key)"))}
fn raw(s:&Store)->String {out(&s.db,"SELECT t.path,t.updated_by,t.updated_at,w.key,w.list_updated_by,w.list_updated_at,w.recorded_at FROM test_files t LEFT JOIN test_file_list_walks w USING(project,path) ORDER BY 1")}
fn setup(n:usize)->(Store,Inventory,Inventory) {let mut s=Store::new();let a=listing("a",n);let mut b=listing("b",n); b.at+=100;puball(&mut s,&a);puball(&mut s,&b);(s,a,b)}
fn bound(s:&Store)->i64 {s.count("SELECT count(*) FROM test_files t JOIN test_file_list_walks w USING(project,path) WHERE t.updated_by=w.list_updated_by AND t.updated_at=w.list_updated_at AND t.updated_at=w.recorded_at AND t.updated_at=777")}
#[test]
fn review_handover_routes() {
 for route in ["root","project","file","failed","failed-publish","delist","project-remove","tentative","cleaner","upgrade","stop","eviction"] {
  let (mut s,mut a,b)=setup(100);assert_eq!(trust(&s,"b"),100);let before=raw(&s);
  match route {
   "delist"=>{a.files.clear();puball(&mut s,&a);},
   "project-remove"=>{a.files.clear();a.projects.clear();puball(&mut s,&a);},
   "tentative"=>{a.tentative=true;for row in a.files.values_mut(){row.key=Some("new".into());}puball(&mut s,&a);},
   "failed-publish"=>{a.failed=withheld::Failed::all();a.files.clear();puball(&mut s,&a);},
   "stop"=>{forget();},
   "eviction"=>{mirror::age();forget();},
   "cleaner"=>{loop {let tx=s.db.transaction().unwrap();let done=crate::service::removal::review_remove_keys(&tx,"a").unwrap();tx.commit().unwrap();if done {break;}forget();assert_eq!(trust(&s,"b"),100);}},
   _=>{let tx=s.db.transaction().unwrap();match route {
    "root"=>{results::invalidate(&tx,"a",None).unwrap();},
    "project"=>{results::invalidate(&tx,"a",Some("app")).unwrap();},
    "file"=>{let files=(0..100).map(file).collect::<Vec<_>>();results::invalidate_files(&tx,"a",&files).unwrap();},
    "failed"=>{withheld::Failed::all().apply(&tx,"a",43).unwrap();},
    "upgrade"=>{for i in 0..100 {let key=format!("dev.results.[\"a\",\"app\",\"t{i}\"]");let val=format!("bad:{{\"run\":\"{}-1\",\"key\":\"k{i}\"}}","a".repeat(32));tx.execute("INSERT INTO meta VALUES (?,?)",[key,val]).unwrap();}crate::results::upgrade::apply(&tx,true).unwrap();},
    _=>unreachable!()
   };tx.commit().unwrap();}
  }
  assert_eq!(trust(&s,"b"),100,"{route}: {}",raw(&s));assert_eq!(bound(&s),100,"{route}");
  if !matches!(route,"stop"|"eviction") {assert_eq!(s.count("SELECT count(*) FROM test_files WHERE updated_by='b'"),100,"{route}");}
  let before_changes=s.db.total_changes();puball(&mut s,&b);assert_eq!(s.db.total_changes(),before_changes,"{route} survivor should not need a repair publication");
  eprintln!("HANDOVER {route} before={} after={} trust=100 bound=100",&before[..before.len().min(250)],&raw(&s)[..raw(&s).len().min(250)]);
 }
}
#[test]
fn review_handover_guards() {
 for damage in [
 "UPDATE test_file_list_walks SET key='other'",
 "UPDATE test_file_list_walks SET list_updated_by='wrong'",
 "UPDATE test_file_list_walks SET list_updated_at=0",
 "UPDATE test_file_list_walks SET recorded_at=0",
 "UPDATE test_file_keys SET key='different-list-key' WHERE worktree_id='b'",
 "UPDATE test_file_keys SET key=NULL WHERE worktree_id='b'",
 "UPDATE test_file_keys SET project='different-project' WHERE worktree_id='b'",
 "UPDATE test_file_keys SET path='different-file' WHERE worktree_id='b'",
 ] {
  let (mut s,_,_)=setup(1);s.other.execute_batch(damage).unwrap();let before=raw(&s);
  let tx=s.db.transaction().unwrap();results::invalidate(&tx,"a",None).unwrap();tx.commit().unwrap();
  assert_eq!(raw(&s),before,"damaged proof must not be renamed: {damage}");eprintln!("HANDOVER GUARD {damage}: {}",raw(&s));
 }
 // An actual other list and key, not just malformed metadata.
 let (mut s,a,mut b)=setup(1);b.files.get_mut(&file(0)).unwrap().key=Some("B-list".into());b.files.get_mut(&file(0)).unwrap().paths=r#"["b-only","t0"]"#.into();puball(&mut s,&b);puball(&mut s,&a);
 assert_eq!(trust(&s,"b"),0);let tx=s.db.transaction().unwrap();results::invalidate(&tx,"a",None).unwrap();tx.commit().unwrap();assert_eq!(trust(&s,"b"),0);assert_eq!(s.count("SELECT count(*) FROM test_files WHERE updated_by='a'"),1);eprintln!("OTHER LIST not trusted: {}",raw(&s));
}
#[test]
fn review_handover_batch() {
 for survivors in [0,1] {let (mut s,_,_)=setup(3);if survivors==1 {puball(&mut s,&listing("c",3));}
 let tx=s.db.transaction().unwrap();let mut batch=results::Invalidation::new(&tx).unwrap();batch.project("a","app").unwrap();batch.project("b","app").unwrap();batch.finish().unwrap();tx.commit().unwrap();
 assert_eq!(s.count("SELECT count(*) FROM test_files WHERE updated_by='a'"),if survivors==0{3}else{0});assert_eq!(trust(&s,"c"),3*survivors);assert_eq!(bound(&s),3);eprintln!("BATCH survivors={survivors}: {}",raw(&s));}
}
#[test]
fn review_handover_child() {
 let Ok(path)=std::env::var("REVIEW_KILL_DB") else {return;};let phase=std::env::var("REVIEW_KILL_PHASE").unwrap();let ready=std::env::var("REVIEW_KILL_READY").unwrap();
 let mut db=Connection::open(path).unwrap();db.busy_timeout(Duration::from_secs(5)).unwrap();forget();
 let notify=move ||{std::fs::write(&ready,"ready").unwrap();std::thread::sleep(Duration::from_secs(120));};
 if phase!="committed" {let table=if phase=="list"{"test_files"}else{"test_file_list_walks"}; db.execute_batch(&format!("CREATE TEMP TABLE review_gap(x); CREATE TEMP TRIGGER review_gap_reached AFTER UPDATE ON main.{table} BEGIN INSERT INTO review_gap VALUES(1); END")).unwrap();db.update_hook(Some(move |action:rusqlite::hooks::Action,_:&str,name:&str,_:i64|{if action==rusqlite::hooks::Action::SQLITE_INSERT && name=="review_gap" {notify();}}));}
 let tx=db.transaction().unwrap();results::invalidate(&tx,"a",None).unwrap();tx.commit().unwrap();
 if phase=="committed" {std::fs::write(std::env::var("REVIEW_KILL_READY").unwrap(),"ready").unwrap();std::thread::sleep(Duration::from_secs(120));}
}
#[test]
fn review_handover_process_death() {
 for phase in ["list","binding","committed"] {
  let (s,_,_)=setup(1);let before=raw(&s);let ready=s._dir.path().join("ready");let path=s._dir.path().join("store.sqlite");
  let mut child=Command::new(std::env::current_exe().unwrap()).args(["--exact","inventory::tests::mirror::review_handover::review_handover_child","--nocapture"]).env("REVIEW_KILL_DB",&path).env("REVIEW_KILL_PHASE",phase).env("REVIEW_KILL_READY",&ready).stdout(Stdio::inherit()).stderr(Stdio::inherit()).spawn().unwrap();
  let end=Instant::now()+Duration::from_secs(20);while !ready.exists() && Instant::now()<end {std::thread::sleep(Duration::from_millis(10));}
  if !ready.exists(){let _=child.kill();panic!("child did not reach {phase}");}
  if phase!="committed" {assert_eq!(raw(&s),before,"dirty transaction was visible");}
  child.kill().unwrap();child.wait().unwrap();let db=Connection::open(&path).unwrap();assert_eq!(db.query_row("PRAGMA integrity_check",[],|r|r.get::<_,String>(0)).unwrap(),"ok");
  if phase=="committed" {assert_eq!(s.count("SELECT count(*) FROM test_files t JOIN test_file_list_walks w USING(project,path) WHERE updated_by='b' AND list_updated_by='b'"),1);assert_eq!(s.count("SELECT count(*) FROM test_file_keys WHERE worktree_id='a' AND key IS NULL"),1);} else {assert_eq!(raw(&s),before);assert_eq!(s.count("SELECT count(*) FROM test_file_keys WHERE worktree_id='a' AND key='k0'"),1);}
  eprintln!("KILL {phase}: {}",raw(&s));
 }
}
#[test]
fn review_handover_rollback() {
 let (mut s,_,b)=setup(1);let before=raw(&s);s.db.execute_batch("CREATE TEMP TRIGGER fail_binding BEFORE UPDATE ON test_file_list_walks BEGIN SELECT RAISE(ABORT,'independent rollback'); END").unwrap();
 {let tx=s.db.transaction().unwrap();assert!(results::invalidate(&tx,"a",None).is_err());}
 assert_eq!(raw(&s),before);s.db.execute_batch("DROP TRIGGER fail_binding").unwrap();
 {let tx=s.db.transaction().unwrap();results::invalidate(&tx,"a",None).unwrap();tx.commit().unwrap();}assert_eq!(trust(&s,"b"),1);assert_eq!(bound(&s),1);puball(&mut s,&b);assert_eq!(bound(&s),1);
}
#[test]
fn review_handover_encodings() {
 use miniz_oxide::{inflate::decompress_to_vec,deflate::compress_to_vec};
 for mode in ["level0","level3","level6","level9","nonfinal","trailing","different","environment"] {
  let (mut s,_,b)=setup(1);let bytes:Vec<u8>=s.db.query_row("SELECT imports FROM test_file_imports",[],|r|r.get(0)).unwrap();let decoded=decompress_to_vec(&bytes).unwrap();let mut stored=compress_to_vec(&decoded,match mode {"level3"=>3,"level6"=>6,"level9"=>9,_=>0});let valid=mode.starts_with("level");
  match mode {"nonfinal"=>stored[0]&=0xfe,"trailing"=>stored.push(0),"different"=>stored=compress_to_vec(b"[]",0),_=>{}}
  s.other.execute("UPDATE test_file_imports SET imports=?,environment=?",rusqlite::params![stored,if mode=="environment" {"different"}else{"env"}]).unwrap();forget();puball(&mut s,&b);
  assert_eq!(s.count("SELECT count(*) FROM test_file_list_walks"),i64::from(valid),"{mode}: {}",raw(&s));
  if valid {assert_eq!(s.count("SELECT count(*) FROM test_files WHERE updated_by='a'"),1,"{mode}");}
  eprintln!("ENCODING {mode} bound={}",i64::from(valid));
 }
}
#[test]
fn review_handover_ownership_guards() {
 // A NULL key with no binding is never a donor and never an SQL error.
 let (mut s,_,_)=setup(1);s.other.execute_batch("DELETE FROM test_file_list_walks; UPDATE test_file_keys SET key=NULL WHERE worktree_id='a'").unwrap();let before=raw(&s);
 {let tx=s.db.transaction().unwrap();results::invalidate(&tx,"a",None).unwrap();tx.commit().unwrap();}assert_eq!(raw(&s),before);
 // With a real donor key, a missing binding does not remove existing hint trust.
 let (mut s,_,_)=setup(1);s.other.execute_batch("DELETE FROM test_file_list_walks").unwrap();
 {let tx=s.db.transaction().unwrap();results::invalidate(&tx,"a",None).unwrap();tx.commit().unwrap();}assert_eq!(trust(&s,"b"),1);assert_eq!(s.count("SELECT count(*) FROM test_files WHERE updated_by='b'"),1);assert_eq!(s.count("SELECT count(*) FROM test_file_list_walks"),0);
 // Withdrawing a non-owner must not re-mark the current owner's unchanged list.
 let (mut s,_,_)=setup(1);s.other.execute_batch("UPDATE test_files SET updated_by='b'; UPDATE test_file_list_walks SET list_updated_by='b'").unwrap();
 s.db.execute_batch("CREATE TEMP TABLE review_nonowner_writes(n); CREATE TEMP TRIGGER review_nonowner AFTER UPDATE ON main.test_files BEGIN INSERT INTO review_nonowner_writes VALUES(1); END").unwrap();
 {let tx=s.db.transaction().unwrap();results::invalidate(&tx,"a",None).unwrap();tx.commit().unwrap();}assert_eq!(s.count("SELECT count(*) FROM review_nonowner_writes"),0);
}
