"""PROBE BRANCH ONLY (032-1355). trace.py <checkout>/rust/crates : one line for each pass of the code lane, with the processor time of its steps and its SQL."""
import sys
from pathlib import Path
R = Path(sys.argv[1])
def patch(name, *pairs):
    p = R / name; s = p.read_text()
    for old, new in pairs:
        assert s.count(old) == 1, (name, s.count(old), old)
        s = s.replace(old, new)
    p.write_text(s)
(R / 'squeal-daemon/src/trace.rs').write_text('''
use rusqlite::{Connection, trace::{TraceEvent, TraceEventCodes}};
use rustix::time::{ClockId, clock_gettime};
use std::{cell::{Cell, RefCell}, collections::BTreeMap, io::Write, sync::Mutex, time::{Instant, SystemTime}};
type Sql = BTreeMap<(String, String), [u64; 3]>;
static SQL: Mutex<Sql> = Mutex::new(BTreeMap::new());
thread_local! {
    static LAST: Cell<u64> = const { Cell::new(0) };
    static STEPS: RefCell<Vec<(&'static str, u64)>> = const { RefCell::new(Vec::new()) };
}
fn cpu() -> u64 {
    let t = clock_gettime(ClockId::ThreadCPUTime);
    t.tv_sec as u64 * 1_000_000 + t.tv_nsec as u64 / 1000
}
pub(crate) fn watch(db: &mut Connection) {
    let name = std::thread::current().name().unwrap_or("?").to_owned();
    let who = if name.starts_with("code.sql") { "lane".to_owned() } else { name.chars().take_while(|c| !c.is_ascii_digit()).collect() };
    let (mut at, mut rows) = (None, 0u64);
    let codes = TraceEventCodes::SQLITE_TRACE_STMT | TraceEventCodes::SQLITE_TRACE_PROFILE | TraceEventCodes::SQLITE_TRACE_ROW;
    let _ = db.trace_v2(codes, Some(move |e: TraceEvent<'_>| match e {
        TraceEvent::Stmt(_, text) if !text.starts_with("--") => (at, rows) = (Some(Instant::now()), 0),
        TraceEvent::Row(_) => rows += 1,
        TraceEvent::Profile(s, _) => {
            let us = at.take().map_or(0, |t: Instant| t.elapsed().as_micros() as u64);
            let text: String = s.sql().split_whitespace().collect::<Vec<_>>().join(" ").chars().take(110).collect();
            let mut all = SQL.lock().unwrap();
            let sum = all.entry((who.clone(), text)).or_default();
            *sum = [sum[0] + 1, sum[1] + us, sum[2] + rows];
        }
        _ => {}
    }));
}
pub(crate) fn begin() {
    LAST.set(cpu());
    STEPS.take();
}
pub(crate) fn mark(step: &'static str) {
    let now = cpu();
    let us = now - LAST.replace(now);
    STEPS.with_borrow_mut(|s| s.push((step, us)));
}
pub(crate) fn end(revision: i64, stale: bool, took: u128) {
    mark("rest");
    let quote = |s: &str| format!("\\"{}\\"", s.replace('\\\\', "\\\\\\\\").replace('"', "\\\\\\""));
    let steps: Vec<_> = STEPS.take().iter().map(|(n, us)| format!("[{},{us}]", quote(n))).collect();
    let sql = std::mem::take(&mut *SQL.lock().unwrap());
    let sql: Vec<_> = sql.iter().map(|((w, q), [n, us, rows])| format!("[{},{},{n},{us},{rows}]", quote(w), quote(q))).collect();
    let at = SystemTime::UNIX_EPOCH.elapsed().map_or(0, |d| d.as_millis());
    let lane = std::thread::current().name().unwrap_or("?").to_owned();
    let line = format!("{{\\"at\\":{at},\\"lane\\":{},\\"revision\\":{revision},\\"stale\\":{stale},\\"took\\":{took},\\"steps\\":[{}],\\"sql\\":[{}]}}\\n", quote(&lane), steps.join(","), sql.join(","));
    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open("/home/runner/work/_temp/passes.ndjson") {
        let _ = f.write_all(line.as_bytes());
    }
}
''')
patch('squeal-daemon/src/lib.rs', ('mod took;\n', 'mod took;\nmod trace;\n'))
patch('squeal-daemon/Cargo.toml', ('rusqlite = { version = "0.44.0", default-features = false, features = ["bundled", "hooks"] }', 'rusqlite = { version = "0.44.0", default-features = false, features = ["bundled", "hooks", "trace"] }'))
patch('squeal-daemon/src/writer/database.rs', ('let db = Connection::open_with_flags(path, flags | own).map_err(io::Error::other)?;', 'let mut db = Connection::open_with_flags(path, flags | own).map_err(io::Error::other)?;\n        if self.kind == StoreKind::Code {\n            crate::trace::watch(&mut db);\n        }'))
patch('squeal-daemon/src/registration/analysis/lane.rs',
      ('            let result = worker.run(&self, input);\n', '            crate::trace::begin();\n            let result = worker.run(&self, input);\n            if self.kind == StoreKind::Code {\n                crate::trace::end(input.revision, self.stale(), began.elapsed().as_millis());\n            }\n'))
M = lambda s: f'        crate::trace::mark("{s}");\n'
patch('squeal-daemon/src/registration/analysis/code.rs',
      ('        self.sources.update(db, input)?;\n', '        self.sources.update(db, input)?;\n' + M('1 files and git')),
      ('        let snapshot = db.read(|tx| plan.read(tx))?;\n        let mut counts', M('2 complexity: cursor and plan') + '        let snapshot = db.read(|tx| plan.read(tx))?;\n' + M('3 complexity: rows') + '        let mut counts'),
      ('        if let Some(batch) = batch {\n            let batch = Arc::new(batch);', M('4 complexity: compute') + '        if let Some(batch) = batch {\n            let batch = Arc::new(batch);'),
      ('        let batch = coverage(db, input,', M('5 complexity: store') + '        let batch = coverage(db, input,'),
      ('        let mut status = db.read(|tx| Progress::code(tx, &db.id))?;\n', M('b coverage: store') + '        let mut status = db.read(|tx| Progress::code(tx, &db.id))?;\n' + M('c totals for the status')),
      ('    let cursor = db.read(|tx| step.read(memory, tx))?;\n    let plan = cursor.plan(memory);\n    let snapshot = db.read(|tx| plan.read(tx))?;\n    let batch = Arc::new(snapshot.compute().map_err(io::Error::other)?);\n',
       M('6 coverage: tests') + '    let cursor = db.read(|tx| step.read(memory, tx))?;\n' + M('7 coverage: read and sign') + '    let plan = cursor.plan(memory);\n' + M('8 coverage: learn records') + '    let snapshot = db.read(|tx| plan.read(tx))?;\n' + M('9 coverage: rows and parts') + '    let batch = Arc::new(snapshot.compute().map_err(io::Error::other)?);\n' + M('a coverage: judge')))
