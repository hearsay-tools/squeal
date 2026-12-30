// Probe copy only. Linux x86_64, CLOCK_THREAD_CPUTIME_ID.
use std::{cell::{Cell,RefCell},io::Write};
#[allow(unsafe_code)]
fn clock() -> u64 {
    unsafe extern "C" { fn clock_gettime(id:i32, t:*mut i64) -> i32; }
    let mut t=[0i64;2];
    // glibc's struct timespec is a pair of longs on this runner.
    assert_eq!(unsafe {clock_gettime(3,t.as_mut_ptr())},0);
    t[0] as u64 * 1000000000 + t[1] as u64
}
fn record(text:String) {
    let _=std::fs::OpenOptions::new().append(true).create(true).open(env!("PROBE")).unwrap().write_all(text.as_bytes());
}
thread_local! {
    static TOTAL: Cell<u64> = const { Cell::new(0) };
    static SQL: RefCell<std::collections::BTreeMap<String,usize>>=RefCell::new(Default::default());
}
pub fn touch(table:&str) { SQL.with_borrow_mut(|tables| {
    if let Some(n)=tables.get_mut(table){*n+=1}else{tables.insert(table.into(),1);}
}); }
pub fn sql(kind:&str,rows:u64) {
    if rows>0 {
        let map=SQL.with_borrow_mut(std::mem::take);
        record(format!("sql {} {}\ntables {:?}\n",kind,rows,map));
    }
}
pub struct Span(&'static str,u64,u64);
impl Span {
    pub fn new(name:&'static str)->Self{Self(name,TOTAL.get(),clock())}
}
impl Drop for Span {
    fn drop(&mut self) {
        let now=clock(); let own=now.saturating_sub(self.2 + TOTAL.get()-self.1);
        if own>30_000 {
            let thread=std::thread::current();
            record(format!("cpu {} {} {}\n",thread.name().unwrap_or("other").replace(' ',"_"),self.0,own));
        }
        TOTAL.set(self.1+clock()-self.2);
    }
}
