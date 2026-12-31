use std::{io::{self,Write},ffi::{CStr,c_void,c_char},path::Path,sync::atomic::{AtomicBool,Ordering::SeqCst}};
use squeal_ci::transfer::{self,ImportOptions,Rekeying};
use rusqlite::ffi;
static ARMED: AtomicBool=AtomicBool::new(false);
static DONE: AtomicBool=AtomicBool::new(false);
unsafe extern "C" fn stmt(_:u32,_:*mut c_void,_:*mut c_void,raw:*mut c_void)->i32{
 if raw.is_null(){return 0}
 let sql=unsafe{CStr::from_ptr(raw.cast()).to_string_lossy()};
 if sql.contains("SELECT DISTINCT c.project,c.test_path FROM known_states s") || sql.contains("WITH RECURSIVE w(id)") {ARMED.store(true,SeqCst);}
 if ARMED.load(SeqCst) && (sql.starts_with("BEGIN IMMEDIATE") || sql.contains("SELECT EXISTS(SELECT 1 FROM checks c CROSS JOIN known_states")) && !DONE.swap(true,SeqCst){
  println!("CUT {}",sql.lines().next().unwrap());io::stdout().flush().unwrap();
  let mut answer=String::new();io::stdin().read_line(&mut answer).unwrap();if answer.trim()!="go" {std::process::exit(2)}
 }
 0
}
unsafe extern "C" fn trace(db:*mut ffi::sqlite3,_:*mut *mut c_char,_:*const ffi::sqlite3_api_routines)->i32{
 unsafe{ffi::sqlite3_trace_v2(db,1,Some(stmt),std::ptr::null_mut())}
}
fn main(){
 let a=std::env::args().skip(1).collect::<Vec<_>>();let bytes=std::fs::read(&a[1]).unwrap();let b=squeal_ci::codec::read_bundle(&bytes).unwrap();
 let root=Path::new(".");let real=a[2]=="real";
 let blobs=if real { squeal_ci::endpoints::committed_inputs(root,b["header"]["commit"].as_str().unwrap()).unwrap() }else{std::collections::HashMap::from([("runtime.js".to_string(),"a".repeat(40)),("Case.ts".to_string(),"b".repeat(40))])};
 let id=if real{squeal_store::layout::worktree_id_for(root).unwrap()}else{"w".into()};
 let here=Rekeying::new(&id,root,Some(&blobs));
 let hash=&a[3];let opts=ImportOptions{import_id:&hash[..16],file_hash:hash,now:if real {std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_millis() as i64} else {100},dry_run:false};
 assert_eq!(unsafe{ffi::sqlite3_auto_extension(Some(trace))},0);
 let result=transfer::import_at(Path::new(&a[0]),&b,opts,&here).unwrap();assert!(DONE.load(SeqCst));println!("{result:?}");
}
