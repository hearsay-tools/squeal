import pathlib
p=pathlib.Path('rust/crates/squeal-cli/src/main.rs')
s=p.read_text().replace('fn main() -> ExitCode {','mod review_sql;\n\nfn main() -> ExitCode {\n    review_sql::install();',1)
p.write_text(s)
p.with_name('review_sql.rs').write_text(r'''
#![allow(unsafe_code)]
// Review-only statement counter, excluded from the product candidate. SQLite
// owns the statement pointers during its STMT callback; no connection changes.
use rusqlite::ffi;
use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::io::Write;
use std::sync::Mutex;
static WRITER: Mutex<Option<std::fs::File>> = Mutex::new(None);
unsafe extern "C" fn trace(kind:c_uint,_ctx:*mut c_void, stmt:*mut c_void,_text:*mut c_void)->c_int {
    if kind == ffi::SQLITE_TRACE_STMT as c_uint {
        let sql = unsafe { ffi::sqlite3_sql(stmt.cast()) };
        if !sql.is_null() {
            let bytes=unsafe { CStr::from_ptr(sql) }.to_bytes();
            if let Ok(mut writer)=WRITER.lock() {
                if let Some(file)=writer.as_mut() {
                    let _=file.write_all(bytes);
                    let _=file.write_all(b"\x00");
                }
            }
        }
    }
    0
}
unsafe extern "C" fn extension(db:*mut ffi::sqlite3,_err:*mut *mut c_char,_api:*const ffi::sqlite3_api_routines)->c_int {
    unsafe { ffi::sqlite3_trace_v2(db,ffi::SQLITE_TRACE_STMT as c_uint,Some(trace),std::ptr::null_mut()); }
    ffi::SQLITE_OK
}
pub fn install() {
    if let Some(dir)=std::env::var_os("SQUEAL_REVIEW_SQL_DIR") {
        let path=std::path::Path::new(&dir).join(format!("{}.sql",std::process::id()));
        *WRITER.lock().unwrap()=Some(std::fs::OpenOptions::new().create(true).append(true).open(path).unwrap());
        unsafe { rusqlite::auto_extension::register_auto_extension(extension).unwrap(); }
    }
}
''')
