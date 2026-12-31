#[test]
#[allow(unsafe_code)]
fn review_quiet_queries() {
    use rusqlite::ffi::*;
    use std::ffi::{CStr,c_void,c_char,c_int};
    use std::cell::RefCell;
    thread_local! { static QUERIES: RefCell<Option<Vec<String>>> = const { RefCell::new(None) }; }
    unsafe extern "C" fn statement(_:u32,_:*mut c_void,p:*mut c_void,_:*mut c_void)->c_int {
        QUERIES.with(|q| if let Some(q)=q.borrow_mut().as_mut(){ unsafe {
            let sql=sqlite3_expanded_sql(p.cast());
            if !sql.is_null() {q.push(CStr::from_ptr(sql).to_string_lossy().to_string());sqlite3_free(sql.cast());}
        }});0
    }
    unsafe extern "C" fn init(db:*mut sqlite3,_:*mut *mut c_char,_:*const sqlite3_api_routines)->c_int {
        unsafe {sqlite3_trace_v2(db,SQLITE_TRACE_STMT as u32,Some(statement),std::ptr::null_mut())}
    }
    unsafe {assert_eq!(sqlite3_auto_extension(Some(init)),0)};
    let mut b=Bed::new(); b.answers=true;
    for i in 0..5 {
        QUERIES.with(|q| *q.borrow_mut()=Some(Vec::new()));
        let result=b.ask(&b.agents[0],false,false);
        let q=QUERIES.with(|q| q.take().unwrap());
        let reads:Vec<_>=q.iter().filter(|s| {let a=s.trim_start().to_ascii_uppercase();a.starts_with("SELECT")||a.starts_with("WITH")}).collect();
        println!("READS {i} quiet={} select={} holds={} runner={} statements={}",result.is_some(),reads.len(),reads.iter().filter(|s|s.contains("hold-told:")).count(),reads.iter().filter(|s|s.contains("failed-runners.")).count(),q.len());
        if i==4 {for s in reads {println!("QUERY {}",s.replace('\n'," "));}}
        if let Some(q)=result {b.settle(0,q.bundle);}
    }
    b.r.writers.close().unwrap();
}
