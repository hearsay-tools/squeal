//! A slow `squeal status` call's timing record (row 011-447; `src/core/status/call-timing.ts`
//! and `src/cli/status-timing.ts`). The CLI begins the timing, each read of the main store that
//! `withStatusStore` makes notes its phases ([`read`]), and the CLI ends it: a call slower than
//! [`SLOW_CALL`] appends one line to `logs/cli-<worktree id>.log`, or under `--json` writes one
//! JSON line on stderr. Nothing is noted while no call is timed.
//!
//! The phases are measured around [`squeal_store::read`], which does not expose its own:
//! `storeOpen` is the time from the read's call to the first run of its body (the open and the
//! transaction's start), `busyRetries` the time from the first run of the body to the last one's
//! start when the store answered busy (`busyAttempts` such retries), `reads` the last body's
//! time. The origin is the `Instant` the binary took at its start, not the process's exec.

use std::cell::RefCell;
use std::io::Write;
use std::path::Path;
use std::time::{Duration, Instant};

use squeal_json::{Object, Value};
use squeal_store::layout::{StorePaths, find_worktree_root, resolve_common_dir, worktree_id_for};
use squeal_store::{ReadOptions, Snapshot, StoreError, StoreKind};

/// `SLOW_CALL_MS`: a call slower than this writes its record.
pub const SLOW_CALL: Duration = Duration::from_millis(5_000);

/// `CallTiming`, each phase in ms, rounded.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CallTiming {
    pub start: f64,
    pub store_open: f64,
    pub busy_retries: f64,
    pub busy_attempts: u32,
    pub sync_settle: f64,
    pub reads: f64,
    pub read_count: u32,
    pub render: f64,
    pub total: f64,
}

struct Running {
    origin: Instant,
    first: Option<f64>,
    last_end: Option<f64>,
    store_open: f64,
    busy_retries: f64,
    busy_attempts: u32,
    sync_settle: f64,
    reads: f64,
    read_count: u32,
}

thread_local! {
    static RUNNING: RefCell<Option<Running>> = const { RefCell::new(None) };
}

fn ms(origin: Instant) -> f64 {
    origin.elapsed().as_secs_f64() * 1000.0
}

/// `beginCallTiming`: times this thread's status call from `origin`.
pub fn begin(origin: Instant) {
    RUNNING.with(|r| {
        *r.borrow_mut() = Some(Running {
            origin,
            first: None,
            last_end: None,
            store_open: 0.0,
            busy_retries: 0.0,
            busy_attempts: 0,
            sync_settle: 0.0,
            reads: 0.0,
            read_count: 0,
        });
    });
}

fn with_running(f: impl FnOnce(&mut Running)) {
    RUNNING.with(|r| {
        if let Some(running) = r.borrow_mut().as_mut() {
            f(running);
        }
    });
}

/// [`squeal_store::read`] with its phases noted while a call is timed.
pub fn read<T>(
    path: &Path,
    kind: StoreKind,
    f: impl FnMut(&Snapshot<'_>) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    read_with(path, kind, ReadOptions::default(), f)
}

/// [`squeal_store::read_with`] with its phases noted while a call is timed.
pub fn read_with<T>(
    path: &Path,
    kind: StoreKind,
    options: ReadOptions,
    mut f: impl FnMut(&Snapshot<'_>) -> Result<T, StoreError>,
) -> Result<T, StoreError> {
    let called = Instant::now();
    with_running(|r| {
        let at = ms(r.origin);
        r.first.get_or_insert(at);
        if let Some(end) = r.last_end {
            r.sync_settle += (at - end).max(0.0);
        }
    });
    let mut first_body: Option<Instant> = None;
    let mut last_body: Option<(Instant, Duration)> = None;
    let mut bodies = 0u32;
    let result = squeal_store::read_with(path, kind, options, |s| {
        let entered = Instant::now();
        first_body.get_or_insert(entered);
        bodies += 1;
        let out = f(s);
        last_body = Some((entered, entered.elapsed()));
        out
    });
    with_running(|r| {
        let first = first_body.unwrap_or_else(Instant::now);
        r.store_open += first.duration_since(called).as_secs_f64() * 1000.0;
        if let Some((entered, took)) = last_body {
            r.busy_retries += entered.duration_since(first).as_secs_f64() * 1000.0;
            r.busy_attempts += bodies.saturating_sub(1);
            r.reads += took.as_secs_f64() * 1000.0;
            r.read_count += 1;
        }
        r.last_end = Some(ms(r.origin));
    });
    result
}

/// `endCallTiming`: the call's phases, or `None` when no call was timed.
pub fn end() -> Option<CallTiming> {
    let r = RUNNING.with(|r| r.borrow_mut().take())?;
    let total = ms(r.origin);
    let start = r.first.unwrap_or(total);
    Some(CallTiming {
        start: start.round(),
        store_open: r.store_open.round(),
        busy_retries: r.busy_retries.round(),
        busy_attempts: r.busy_attempts,
        sync_settle: r.sync_settle.round(),
        reads: r.reads.round(),
        read_count: r.read_count,
        render: (total - r.last_end.unwrap_or(start)).round(),
        total: total.round(),
    })
}

/// `callTimingText(t)`.
pub fn timing_text(t: &CallTiming) -> String {
    let n = squeal_json::number;
    format!(
        "start {} ms, store open {} ms, busy retries {} ms ({}), sync settle {} ms, reads {} ms ({}), render {} ms",
        n(t.start),
        n(t.store_open),
        n(t.busy_retries),
        t.busy_attempts,
        n(t.sync_settle),
        n(t.reads),
        t.read_count,
        n(t.render)
    )
}

/// `writeRecord(timing, args, io, code)`: under `--json`, `{"slowStatusCall":{...}}` on
/// `stderr`; else a line in the worktree's CLI log, `logs/cli-<id>.log` beside its daemon's,
/// when the worktree has a Squeal store. `at` is the real clock's ISO time. A log that cannot be
/// written never fails the call.
pub fn write_record(
    timing: &CallTiming,
    args: &[String],
    cwd: &Path,
    code: Option<u8>,
    at: &str,
    stderr: &mut dyn Write,
) {
    let exit = code.map_or(Value::Null, |c| Value::Int(i64::from(c)));
    if args.iter().any(|a| a == "--json") {
        let mut record = Object::new();
        record.insert("at", at);
        let list = args.iter().map(|a| Value::from(a.as_str())).collect();
        record.insert("args", Value::Array(list));
        record.insert("exit", exit);
        for (key, value) in fields(timing) {
            record.insert(key, value);
        }
        let mut line = Object::new();
        line.insert("slowStatusCall", Value::Object(record));
        let _ = writeln!(stderr, "{}", squeal_json::to_string(&Value::Object(line)));
        return;
    }
    let _ = append_log(timing, args, cwd, code, at);
}

fn append_log(
    timing: &CallTiming,
    args: &[String],
    cwd: &Path,
    code: Option<u8>,
    at: &str,
) -> std::io::Result<()> {
    let Some(root) = find_worktree_root(cwd) else {
        return Ok(());
    };
    let Ok(Some(common)) = resolve_common_dir(&root) else {
        return Ok(());
    };
    let dir = StorePaths::of(&common).dir;
    if !dir.exists() {
        return Ok(());
    }
    let id = worktree_id_for(&root)?;
    let logs = dir.join("logs");
    std::fs::create_dir_all(&logs)?;
    let exit = code.map_or("thrown".to_owned(), |c| c.to_string());
    let line = format!(
        "{at} slow status call: {} ms ({}), exit {exit}: squeal status {}\n",
        squeal_json::number(timing.total),
        timing_text(timing),
        args.join(" ")
    );
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(logs.join(format!("cli-{id}.log")))?
        .write_all(line.as_bytes())
}

fn fields(t: &CallTiming) -> [(&'static str, Value); 9] {
    [
        ("start", Value::Real(t.start)),
        ("storeOpen", Value::Real(t.store_open)),
        ("busyRetries", Value::Real(t.busy_retries)),
        ("busyAttempts", Value::Int(i64::from(t.busy_attempts))),
        ("syncSettle", Value::Real(t.sync_settle)),
        ("reads", Value::Real(t.reads)),
        ("readCount", Value::Int(i64::from(t.read_count))),
        ("render", Value::Real(t.render)),
        ("total", Value::Real(t.total)),
    ]
}

#[cfg(test)]
mod tests {
    use super::{CallTiming, timing_text, write_record};
    use std::path::Path;

    const T: CallTiming = CallTiming {
        start: 4210.0,
        store_open: 12.0,
        busy_retries: 0.0,
        busy_attempts: 0,
        sync_settle: 2100.0,
        reads: 30.0,
        read_count: 3,
        render: 8.0,
        total: 6360.0,
    };

    #[test]
    fn words_the_phases_as_call_timing_text() {
        assert_eq!(
            timing_text(&T),
            "start 4210 ms, store open 12 ms, busy retries 0 ms (0), sync settle 2100 ms, reads 30 ms (3), render 8 ms"
        );
    }

    #[test]
    fn under_json_the_record_is_one_line_on_stderr() {
        let mut err = Vec::new();
        let args = vec!["--json".to_owned()];
        write_record(
            &T,
            &args,
            Path::new("/nowhere"),
            Some(0),
            "2026-12-12T00:00:00.000Z",
            &mut err,
        );
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "{\"slowStatusCall\":{\"at\":\"2026-12-12T00:00:00.000Z\",\"args\":[\"--json\"],\"exit\":0,\"start\":4210,\"storeOpen\":12,\"busyRetries\":0,\"busyAttempts\":0,\"syncSettle\":2100,\"reads\":30,\"readCount\":3,\"render\":8,\"total\":6360}}\n"
        );
    }

    #[test]
    fn text_outside_a_worktree_writes_nothing() {
        let mut err = Vec::new();
        write_record(&T, &[], Path::new("/nowhere"), None, "t", &mut err);
        assert!(err.is_empty());
    }
}
