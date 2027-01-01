
/// PROBE BRANCH ONLY: one line for each statement, while the folder /home/runner/probe-sql exists.
#[allow(unsafe_code, clippy::all)]
mod probe_sql {
    use rusqlite::ffi::*;
    use std::{
        collections::HashMap,
        ffi::{CStr, c_int, c_uint, c_void},
        fs::File,
        io::Write,
        sync::{Mutex, OnceLock},
        time::{Instant, SystemTime},
    };
    static FILE: OnceLock<Option<Mutex<File>>> = OnceLock::new();
    static OPEN: Mutex<Option<HashMap<usize, (Instant, u64, u64)>>> = Mutex::new(None);

    pub fn on(db: &rusqlite::Connection, kind: &str) {
        let file = FILE.get_or_init(|| {
            let mut options = std::fs::OpenOptions::new();
            let file = options.append(true).create(true).open("/home/runner/probe-sql/log");
            file.ok().map(Mutex::new)
        });
        if file.is_none() {
            return;
        }
        let which = match kind {
            "store.sqlite" => 0usize,
            "code.sqlite" => 1,
            _ => 2,
        };
        unsafe {
            sqlite3_trace_v2(db.handle(), 1 | 2 | 4, Some(tell), which as *mut c_void);
        }
    }

    unsafe extern "C" fn tell(
        what: c_uint,
        which: *mut c_void,
        p: *mut c_void,
        _: *mut c_void,
    ) -> c_int {
        let statement = p as *mut sqlite3_stmt;
        let mut open = OPEN.lock().unwrap();
        let open = open.get_or_insert_with(HashMap::new);
        let new = || (Instant::now(), 0, 0);
        if what == 1 {
            open.entry(p as usize).or_insert_with(new);
            return 0;
        }
        if what == 4 {
            let row = open.entry(p as usize).or_insert_with(new);
            row.1 += 1;
            unsafe {
                for i in 0..sqlite3_column_count(statement) {
                    row.2 += match sqlite3_column_type(statement, i) {
                        3 | 4 => sqlite3_column_bytes(statement, i) as u64,
                        5 => 0,
                        _ => 8,
                    };
                }
            }
            return 0;
        }
        let Some((at, rows, bytes)) = open.remove(&(p as usize)) else {
            return 0;
        };
        let (mut pages, mut high) = (0, 0);
        let (steps, sql) = unsafe {
            sqlite3_db_status(sqlite3_db_handle(statement), 8, &mut pages, &mut high, 1);
            let sql = sqlite3_sql(statement);
            let sql = if sql.is_null() {
                String::new()
            } else {
                CStr::from_ptr(sql).to_string_lossy().into_owned()
            };
            (sqlite3_stmt_status(statement, 4, 1), sql)
        };
        let words: Vec<_> = sql.split_whitespace().collect();
        let sql: String = words.join(" ").replace(['\\', '"'], "'");
        let sql: String = sql.chars().take(400).collect();
        let t = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).unwrap();
        let line = format!(
            "{{\"t\":{},\"pid\":{},\"db\":{},\"us\":{},\"rows\":{rows},\"bytes\":{bytes},\"pages\":{pages},\"vm\":{steps},\"thread\":\"{}\",\"sql\":\"{sql}\"}}\n",
            t.as_micros(),
            std::process::id(),
            which as usize,
            at.elapsed().as_micros(),
            std::thread::current().name().unwrap_or("-").replace(['"', '\\'], ""),
        );
        if let Some(Some(file)) = FILE.get() {
            let _ = file.lock().unwrap().write_all(line.as_bytes());
        }
        0
    }
}
