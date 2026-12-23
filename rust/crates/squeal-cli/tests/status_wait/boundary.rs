//! The deadline boundary with a slow plain `Status` call (beta.5 R6,
//! 032-348; `research/beta-5-r5-confirmation.md` F4). The relay adds 70 ms
//! to every non-refresh `Status` request only. A result stored with a full
//! pass left settles the wait; one stored after the deadline
//! does not; one crossing the last pass is never a verdict from a moved cut,
//! and no outcome waits past the deadline.
use super::{
    Repo,
    pace::{after, finish, ready},
    relay::{Call, REFRESH, Relay, STATUS},
};
use rusqlite::OpenFlags;
use squeal_json::{Value, parse};
use std::{
    process::{Child, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread::{self, JoinHandle, sleep},
    time::{Duration, Instant},
};

pub(super) const SLOW: Duration = Duration::from_millis(70);
/// Return after the deadline: final formatting, not another pass.
const RETURN: i64 = 250;

pub(super) fn slow_status(r: &Repo) -> Relay {
    Relay::new(r, |s| {
        if s.tag == STATUS {
            sleep(SLOW);
        }
        false
    })
}

pub(super) fn spawn_via(r: &Repo, relay: &Relay, args: &[&str]) -> (Child, Instant) {
    let child = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("XDG_RUNTIME_DIR", relay.runtime())
        .args([&["status", "--json"][..], args].concat())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    (child, Instant::now())
}

/// When the store was first observed (polled every 5 ms) to hold more passes
/// than at the start, on the relay's clock: an upper bound on the durable
/// commit, as distinct from the release and the last read. The observer
/// opens the store read-only, so it never creates one; a baseline it cannot
/// read fails the test instead of passing for a publication; it stops when
/// dropped.
pub(super) struct Published {
    at: Arc<Mutex<Option<Duration>>>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}
impl Published {
    pub fn watch(r: &Repo, relay: &Relay) -> Self {
        let db = r.root.join(".git/squeal/store.sqlite");
        let count = move || -> rusqlite::Result<i64> {
            rusqlite::Connection::open_with_flags(&db, OpenFlags::SQLITE_OPEN_READ_ONLY)?.query_row(
                "SELECT count(*) FROM results WHERE outcome='pass'",
                [],
                |row| row.get(0),
            )
        };
        let first = count().unwrap_or_else(|e| panic!("no baseline pass count: {e}"));
        let at = Arc::new(Mutex::new(None));
        let stop = Arc::new(AtomicBool::new(false));
        let started = Instant::now() - relay.elapsed();
        let (seen, stopped) = (at.clone(), stop.clone());
        let thread = thread::spawn(move || {
            let by = Instant::now() + Duration::from_secs(20);
            while Instant::now() < by && !stopped.load(Ordering::Relaxed) {
                if count().is_ok_and(|n| n > first) {
                    *seen.lock().unwrap() = Some(started.elapsed());
                    return;
                }
                sleep(Duration::from_millis(5));
            }
        });
        Self {
            at,
            stop,
            thread: Some(thread),
        }
    }
    pub fn at(&self) -> Option<Duration> {
        *self.at.lock().unwrap()
    }
}
impl Drop for Published {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

/// A checkpoint's cut. The reply must be a complete success: a missing or
/// malformed reply fails the test rather than comparing as equal.
pub(super) fn cut(c: &Call) -> Vec<Value> {
    let v =
        parse(&c.reply).unwrap_or_else(|e| panic!("checkpoint reply unreadable ({e:?}): {c:?}"));
    assert_eq!(v[2], Value::from(true), "checkpoint refused: {c:?}");
    let o = &v[3];
    [
        "revision", "passed", "failed", "unknown", "pending", "total", "result",
    ]
    .iter()
    .map(|k| {
        let field = o[*k].clone();
        assert!(!field.is_null(), "checkpoint has no {k}: {c:?}");
        field
    })
    .collect()
}

/// A settled verdict needs its own pass's before and proof checkpoints to
/// agree: the last two plain checkpoints the wait made.
pub(super) fn assert_fresh_cut(relay: &Relay, why: &str) {
    let calls = relay.calls();
    assert!(
        calls.iter().any(|c| c.tag == REFRESH && c.success()),
        "no completed Refresh: {why}"
    );
    let cps: Vec<&Call> = calls.iter().filter(|c| c.plain_checkpoint()).collect();
    let [.., before, proof] = cps[..] else {
        panic!("no before and proof checkpoints: {why}");
    };
    assert_eq!(
        (before.checkpoint, proof.checkpoint),
        (1, 2),
        "not one pass's before and proof: {why}"
    );
    assert!(before.written && proof.written, "unwritten cut: {why}");
    assert_eq!(cut(before), cut(proof), "settled on a moved cut: {why}");
}

fn why(
    relay: &Relay,
    released: Duration,
    published: &Published,
    v: &Value,
    stderr: &str,
) -> String {
    let observed = published.at();
    relay.drain();
    let why = format!(
        "released at {released:?}, first observed stored at {:?}, calls (start, duration, kind):{}\n{stderr}\n{v}",
        observed,
        relay.timeline()
    );
    relay.assert_exercised(&why);
    if !relay.calls().iter().any(|c| c.tag == STATUS && c.success()) {
        eprintln!(
            "release {released:?}, no completed plain Status: {}",
            relay.timeline()
        );
    }
    why
}

// F4: R5 planned its last pass without the plain Status call a refresh pass
// does not make. 70 ms on that call alone missed a result published about
// 450 ms before the deadline in 4 of 4 runs.
#[test]
fn a_slow_plain_status_still_settles_a_result_in_the_last_second() {
    let r = ready();
    super::pace::armed(&r);
    let relay = slow_status(&r);
    let published = Published::watch(&r, &relay);
    let (child, started) = spawn_via(&r, &relay, &["--wait=2500", "x.test.mjs"]);
    after(started, 1950);
    super::pace::release(&r);
    let released = relay.elapsed();
    let (code, v, stderr) = finish(child);
    let why = why(&relay, released, &published, &v, &stderr);
    let sel = &v["selection"];
    assert_eq!(code, Some(0), "{why}");
    assert_eq!(sel["outcome"], "settled", "{why}");
    assert_eq!(sel["result"], "pass", "{why}");
    assert!(sel["waitedMs"].as_i64().unwrap() < 2500, "{why}");
    assert_fresh_cut(&relay, &why);
}

// The control: published after the deadline is no verdict, and the slow
// call does not carry the wait past it.
#[test]
fn a_slow_plain_status_does_not_turn_a_late_result_into_a_verdict() {
    let r = ready();
    super::pace::armed(&r);
    let relay = slow_status(&r);
    let published = Published::watch(&r, &relay);
    let (child, started) = spawn_via(&r, &relay, &["--wait=1500", "x.test.mjs"]);
    after(started, 1800);
    super::pace::release(&r);
    let released = relay.elapsed();
    let (code, v, stderr) = finish(child);
    let why = why(&relay, released, &published, &v, &stderr);
    let sel = &v["selection"];
    assert_eq!(code, Some(3), "{why}");
    assert_eq!(sel["outcome"], "timeout", "{why}");
    assert_eq!(sel["result"], "none", "{why}");
    let waited = sel["waitedMs"].as_i64().unwrap();
    assert!((1500..1500 + RETURN).contains(&waited), "{why}");
    r.status(&["--wait=10000", "x.test.mjs"], 0);
}

// Release just before the deadline: durable publication can land before,
// during or after the last pass. Either outcome is honest; a verdict must
// come from a cut that did not move, and the wait never runs over.
#[test]
fn a_publication_crossing_the_last_pass_is_never_a_stale_verdict() {
    let r = ready();
    for release_at in [1250, 1350, 1450] {
        super::pace::armed(&r);
        let relay = slow_status(&r);
        let published = Published::watch(&r, &relay);
        let (child, started) = spawn_via(&r, &relay, &["--wait=1500", "x.test.mjs"]);
        after(started, release_at);
        super::pace::release(&r);
        let released = relay.elapsed();
        let (code, v, stderr) = finish(child);
        let why = why(&relay, released, &published, &v, &stderr);
        let sel = &v["selection"];
        let waited = sel["waitedMs"].as_i64().unwrap();
        assert!(waited < 1500 + RETURN, "{why}");
        match code {
            Some(0) => {
                assert_eq!(sel["outcome"], "settled", "{why}");
                assert_eq!(sel["result"], "pass", "{why}");
                assert_fresh_cut(&relay, &why);
            }
            Some(3) => {
                assert_eq!(sel["outcome"], "timeout", "{why}");
                assert_ne!(sel["result"], "pass", "{why}");
                assert!(waited >= 1500, "{why}");
            }
            _ => panic!("{why}"),
        }
        r.status(&["--wait=10000", "x.test.mjs"], 0);
    }
}
