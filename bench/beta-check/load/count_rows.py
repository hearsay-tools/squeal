"""Probe only: the writer names each statement and the rows that it changed, with and without those of triggers."""
import sys
from pathlib import Path
root = Path(sys.argv[1])
def sub(path, a, b):
    p = root / path; s = p.read_text(); assert s.count(a) == 1, (path, a, s.count(a)); p.write_text(s.replace(a, b))
w = 'crates/squeal-daemon/src/writer/transaction.rs'
sub(w, "        let before = db.total_changes();\n", "        let before = db.total_changes();\n        crate::rows_probe::start(db);\n")
sub(w, "                    self.queue.record(&job, whole, rows, false);\n", "                    self.queue.record(&job, whole, rows, false);\n                    crate::rows_probe::end(&job.root, &format!(\"{:?} {:?}\", self.store.kind, job.priority), rows);\n")
lib = root / 'crates/squeal-daemon/src/lib.rs'
lib.write_text(lib.read_text() + "\nmod rows_probe;\n")
(root / 'crates/squeal-daemon/src/rows_probe.rs').write_text('''//! Probe only.
#![allow(unsafe_code, clippy::all, clippy::pedantic)]
use rusqlite::{Connection, ffi};
use std::{cell::RefCell, collections::BTreeMap, ffi::{CStr, c_int, c_uint, c_void}, io::Write};

#[derive(Default)]
struct Seen { last: i64, rows: BTreeMap<String, (i64, i64, i64)> }
thread_local! { static SEEN: RefCell<Seen> = RefCell::default(); }

unsafe extern "C" fn note(_: c_uint, _: *mut c_void, p: *mut c_void, _: *mut c_void) -> c_int {
    let (sql, total, direct) = unsafe {
        let stmt = p.cast::<ffi::sqlite3_stmt>();
        let db = ffi::sqlite3_db_handle(stmt);
        let sql = ffi::sqlite3_sql(stmt);
        let sql = if sql.is_null() { String::new() } else { CStr::from_ptr(sql).to_string_lossy().into_owned() };
        (sql, ffi::sqlite3_total_changes64(db), ffi::sqlite3_changes64(db))
    };
    let _ = SEEN.try_with(|s| {
        let mut s = s.borrow_mut();
        let rows = total - s.last;
        s.last = total;
        if rows > 0 {
            let sql = sql.split_whitespace().collect::<Vec<_>>().join(" ");
            let e = s.rows.entry(sql.chars().take(150).collect()).or_default();
            e.0 += 1; e.1 += direct; e.2 += rows;
        }
    });
    0
}

pub fn start(db: &Connection) {
    unsafe {
        ffi::sqlite3_trace_v2(db.handle(), ffi::SQLITE_TRACE_PROFILE as c_uint, Some(note), std::ptr::null_mut());
        let total = ffi::sqlite3_total_changes64(db.handle());
        SEEN.with(|s| *s.borrow_mut() = Seen { last: total, rows: BTreeMap::new() });
    }
}

pub fn end(root: &str, kind: &str, rows: u64) {
    if rows == 0 { return; }
    static TO: std::sync::LazyLock<Option<std::sync::Mutex<std::fs::File>>> = std::sync::LazyLock::new(|| {
        let home = std::env::var_os("HOME").or_else(|| std::env::var_os("SQUEAL_NATIVE_HOME"));
        let path = home.map_or_else(std::env::temp_dir, std::path::PathBuf::from).join("rows_probe.txt");
        Some(std::fs::OpenOptions::new().create(true).append(true).open(path).ok()?.into())
    });
    let Some(to) = &*TO else { return };
    let at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs_f64();
    let mut to = to.lock().unwrap();
    let _ = writeln!(to, "TX\\t{at:.3}\\t{root}\\t{kind}\\t{rows}");
    SEEN.with(|s| for (sql, (n, direct, all)) in &s.borrow().rows {
        let _ = writeln!(to, "SQL\\t{at:.3}\\t{n}\\t{direct}\\t{all}\\t{sql}");
    });
}
''')
