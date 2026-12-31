use rusqlite::{ffi,Connection,Error};
use squeal_ci::transfer::{Upload,ScratchStore};
use squeal_json::{array,object};
use std::sync::atomic::{AtomicUsize,Ordering::SeqCst};
use std::ffi::{CStr,c_void};
static FILES:AtomicUsize=AtomicUsize::new(0);
unsafe extern "C" fn statement(_:u32,_:*mut c_void,_:*mut c_void,s:*mut c_void)->i32{
 if !s.is_null() && unsafe{CStr::from_ptr(s.cast())}.to_bytes().starts_with(b"SELECT EXISTS(SELECT 1 FROM checks c CROSS JOIN known_states") {FILES.fetch_add(1,SeqCst);}
 0
}
fn upload(path:&str)->Upload{
 let f=|name:&str| object!{"project"=>"unit","path"=>name};
 let b=object!{"header"=>object!{"keyFormat"=>21},"testFiles"=>array![f("first"),f(path)]};
 Upload::new(b,"h".into(),"imp".into(),10).unwrap()
}
fn fail(db:&Connection){
 let bad=upload(&"x".repeat(8000));FILES.store(0,SeqCst);
 let old=unsafe{ffi::sqlite3_limit(db.handle(),ffi::SQLITE_LIMIT_LENGTH,4096)};
 let e=bad.protected(db).unwrap_err();
 unsafe{ffi::sqlite3_limit(db.handle(),ffi::SQLITE_LIMIT_LENGTH,old)};
 println!("first query stepped {} times; second bind failed: {e:?}, autocommit={}",FILES.load(SeqCst),db.is_autocommit());
 assert!(e.to_string().contains("too big") || e.to_string().contains("too large") || matches!(e,Error::SqliteFailure(ref err,_) if err.extended_code.get()==ffi::SQLITE_TOOBIG));
 assert_eq!(FILES.load(SeqCst),1);
}
fn main(){
 let s=ScratchStore::new().unwrap();let db=s.connection();let u=upload("second");
 db.execute_batch("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES (1,'file','unit','first','',0,1),(2,'file','unit','second','',0,1);INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES('a',1,'fail','current');").unwrap();
 assert_eq!(unsafe{ffi::sqlite3_trace_v2(db.handle(),1,Some(statement),std::ptr::null_mut())},0);
 assert_eq!(u.protected(db).unwrap()["unit"].len(),1);assert!(db.is_autocommit());fail(db);assert!(db.is_autocommit());
 for action in ["ROLLBACK","COMMIT"]{
  db.execute_batch("BEGIN IMMEDIATE; INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES('b',2,'fail','current');").unwrap();
  assert_eq!(u.protected(db).unwrap()["unit"].len(),2);assert!(!db.is_autocommit());fail(db);assert!(!db.is_autocommit());
  assert_eq!(u.protected(db).unwrap()["unit"].len(),2);
  db.execute_batch(action).unwrap();assert!(db.is_autocommit());let n=u.protected(db).unwrap()["unit"].len();assert_eq!(n,if action=="COMMIT"{2}else{1});println!("outer {action}: protected={n}, autocommit={}",db.is_autocommit());assert!(db.is_autocommit());
 }
 db.execute_batch("BEGIN IMMEDIATE;ROLLBACK;").unwrap();println!("fresh writer ok")
}
