use std::{cell::RefCell,io::Write};
fn record(text:String) {
    let _=std::fs::OpenOptions::new().append(true).create(true).open(env!("PROBE")).unwrap().write_all(text.as_bytes());
}
thread_local! {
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
