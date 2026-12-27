//! Temporary, 032-1031: rows written per statement and table, for the log.
use rusqlite::Connection;
use rusqlite::trace::{TraceEvent, TraceEventCodes};
use std::{cell::RefCell, collections::BTreeMap, ptr::null_mut};

struct Counts {
    db: *mut rusqlite::ffi::sqlite3,
    last: i64,
    by: BTreeMap<String, i64>,
}
thread_local! {
    static COUNTS: RefCell<Counts> =
        const { RefCell::new(Counts { db: null_mut(), last: 0, by: BTreeMap::new() }) };
}

#[allow(unsafe_code)]
fn total(db: *mut rusqlite::ffi::sqlite3) -> i64 {
    // SAFETY: the writer's thread uses it between `begin` and `line` only.
    unsafe { rusqlite::ffi::sqlite3_total_changes64(db) }
}

#[allow(unsafe_code)]
pub fn begin(db: &mut Connection) {
    // SAFETY: read on this thread while the connection lives.
    let raw = unsafe { db.handle() };
    COUNTS.set(Counts {
        db: raw,
        last: total(raw),
        by: BTreeMap::new(),
    });
    let _ = db.trace_v2(
        TraceEventCodes::SQLITE_TRACE_PROFILE,
        Some(|event: TraceEvent<'_>| {
            let TraceEvent::Profile(stmt, _) = event else {
                return;
            };
            COUNTS.with_borrow_mut(|c| {
                let now = total(c.db);
                let rows = now - std::mem::replace(&mut c.last, now);
                if rows == 0 {
                    return;
                }
                let sql = stmt.sql();
                let words = sql.split(|s: char| s.is_whitespace() || s == '(');
                let words: Vec<_> = words.filter(|w| !w.is_empty()).take(60).collect();
                let at = |w: &str| words.iter().position(|x| x.eq_ignore_ascii_case(w));
                let of = |i: Option<usize>| i.and_then(|i| words.get(i + 1)).copied();
                let name = if let Some(into) = of(at("INTO")) {
                    format!("insert {into}")
                } else if let Some(t) = of(at("DELETE").map(|i| i + 1)) {
                    format!("delete {t}")
                } else {
                    format!("update {}", of(at("UPDATE")).unwrap_or("?"))
                };
                *c.by.entry(name).or_default() += rows;
            });
        }),
    );
}

pub fn line(kind: &str, rows: u64) -> Option<String> {
    let c = COUNTS.replace(Counts {
        db: null_mut(),
        last: 0,
        by: BTreeMap::new(),
    });
    let by: Vec<_> = c.by.iter().map(|(t, n)| format!("{t} {n}")).collect();
    (rows > 0).then(|| format!("TRACE rows {rows} by {kind}: {}", by.join(", ")))
}
