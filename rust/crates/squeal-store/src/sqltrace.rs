//! TEMPORARY (032-1054), a measurement: one line per SQL statement and mark
//! into `/tmp/sqltrace.log`, while `/tmp/sqltrace.on` exists.
use rusqlite::{
    Connection,
    trace::{TraceEvent, TraceEventCodes},
};
use std::{
    collections::HashMap,
    fs::File,
    io::Write,
    path::Path,
    sync::OnceLock,
    time::{SystemTime, UNIX_EPOCH},
};

fn log() -> Option<&'static File> {
    static LOG: OnceLock<Option<File>> = OnceLock::new();
    LOG.get_or_init(|| {
        let on = Path::new("/tmp/sqltrace.on").exists();
        let open = || {
            File::options()
                .create(true)
                .append(true)
                .open("/tmp/sqltrace.log")
        };
        on.then(open)?.ok()
    })
    .as_ref()
}
fn write(kind: &str, ms: f64, rows: u64, text: &str) {
    let Some(mut log) = log() else { return };
    let at = SystemTime::now().duration_since(UNIX_EPOCH).unwrap();
    let io = std::fs::read_to_string("/proc/self/io").unwrap_or_default();
    let read = io.lines().find_map(|l| l.strip_prefix("read_bytes: "));
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let line = format!(
        "{}\t{:.3}\t{}\t{kind}\t{ms:.1}\t{rows}\t{text}\n",
        std::process::id(),
        at.as_secs_f64(),
        read.unwrap_or("0"),
    );
    let _ = log.write_all(line.as_bytes());
}
pub fn mark(text: &str) {
    write("mark", 0., 0, text);
}
pub fn trace(db: &mut Connection) {
    if log().is_none() {
        return;
    }
    let mut rows = HashMap::<String, u64>::new();
    let events = TraceEventCodes::SQLITE_TRACE_PROFILE | TraceEventCodes::SQLITE_TRACE_ROW;
    let _ = db.trace_v2(
        events,
        Some(move |e: TraceEvent<'_>| match e {
            TraceEvent::Row(s) => match rows.get_mut(&*s.sql()) {
                Some(n) => *n += 1,
                None => drop(rows.insert(s.sql().into_owned(), 1)),
            },
            TraceEvent::Profile(s, took) => {
                let n = rows.remove(&*s.sql()).unwrap_or(0);
                write("sql", took.as_secs_f64() * 1e3, n, &s.sql());
            }
            _ => (),
        }),
    );
}
