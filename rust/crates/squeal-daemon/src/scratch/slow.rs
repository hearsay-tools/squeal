//! What took long while a daemon started or stopped, and each write that held a
//! store for long: one line in the daemon's log, for a person (032-714). No path, name or
//! text of a test is in it.
use super::Scratch;
use squeal_store::StoreKind;
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_millis(300);

/// TEMPORARY (032-1037): CPU of the process and what it read from the disk.
fn used() -> (u64, u64) {
    (clock(libc::CLOCK_PROCESS_CPUTIME_ID), {
        let io = std::fs::read_to_string("/proc/self/io").unwrap_or_default();
        let line = io.lines().find_map(|l| l.strip_prefix("read_bytes: "));
        line.and_then(|n| n.parse().ok()).unwrap_or(0)
    })
}
#[allow(unsafe_code)]
pub(crate) fn clock(id: libc::clockid_t) -> u64 {
    let mut t = libc::timespec {
        tv_sec: 0,
        tv_nsec: 0,
    };
    unsafe { libc::clock_gettime(id, &mut t) };
    t.tv_sec as u64 * 1_000_000_000 + t.tv_nsec as u64
}

/// Of a stop. Whoever stops a daemon waits for all of it.
const STOP: Duration = Duration::from_millis(250);

/// The parts of one start or stop, one after the other.
pub(crate) struct Start<'a> {
    stops: bool,
    scratch: &'a Scratch,
    /// None: the daemon's own, before it serves a worktree.
    worktree: Option<&'a str>,
    began: Instant,
    since: Instant,
    used: (u64, u64),
}

impl<'a> Start<'a> {
    pub fn new(scratch: &'a Scratch, worktree: Option<&'a str>) -> Self {
        let now = Instant::now();
        Self {
            stops: false,
            scratch,
            worktree,
            began: now,
            since: now,
            used: used(),
        }
    }

    /// Of a stop that began at `began`.
    pub fn stopping(scratch: &'a Scratch, worktree: Option<&'a str>, began: Instant) -> Self {
        Self {
            stops: true,
            scratch,
            worktree,
            began,
            since: began,
            used: used(),
        }
    }

    /// `part` ends here, and the next one begins.
    pub fn done(&mut self, part: &str) {
        let now = Instant::now();
        let u = used();
        if !self.stops
            && let Some(id) = self.worktree
        {
            let line = format!(
                "TRACE part {part}: {:.1} ms, cpu {:.1} ms, read {} KiB",
                (now - self.since).as_secs_f64() * 1e3,
                (u.0 - self.used.0) as f64 / 1e6,
                (u.1 - self.used.1) / 1024
            );
            self.scratch.log(id, &line);
        }
        self.used = u;
        self.say(part, now - self.since);
        self.since = Instant::now();
    }

    /// All parts together, up to here.
    pub fn whole(&self, what: &str) {
        self.say(what, self.began.elapsed());
    }

    fn say(&self, part: &str, took: Duration) {
        if self.stops {
            self.scratch.log_stop(self.worktree, part, took);
        } else if let Some(line) = slow(part, took) {
            self.scratch.log_slow(self.worktree, line);
        }
    }
}

/// One transaction of a writer.
pub(crate) struct Held {
    pub store: StoreKind,
    pub kind: &'static str,
    pub whole: Duration,
    pub commit: Duration,
    pub rows: u64,
}

impl Scratch {
    pub(crate) fn log_held(&self, worktree: &str, held: &Held) {
        if let Some(line) = held.line() {
            self.log_slow(Some(worktree), line);
        }
    }

    /// Written before the next part begins: the process may end after this one,
    /// or be killed in the next.
    pub(crate) fn log_stop(&self, worktree: Option<&str>, part: &str, took: Duration) {
        let own = || self.own_log();
        if let Some(line) = slow_stop(part, took)
            && let Some(id) = worktree.map(str::to_owned).or_else(own)
        {
            self.log(&id, &line);
        }
    }

    /// The write-ahead log of `store` went into its file.
    pub(crate) fn log_merged(&self, store: StoreKind, took: Duration) {
        if took > LONG {
            let (store, ms) = (store.file_name(), took.as_millis());
            let line = format!("long clean-up: {ms} ms to empty the write-ahead log of {store}");
            self.log_slow(None, line);
        }
    }

    /// Nobody waits for the line. Some writes belong to no worktree.
    fn log_slow(&self, worktree: Option<&str>, line: String) {
        let id = |id: &&str| id.len() == 16 && id.bytes().all(|b| b.is_ascii_hexdigit());
        let id = worktree.filter(id).map(str::to_owned);
        if let Some(id) = id.or_else(|| self.own_log()) {
            self.log_later(&id, line);
        }
    }
}

fn slow(part: &str, took: Duration) -> Option<String> {
    (took > LONG).then(|| format!("slow start: {part} {} ms", took.as_millis()))
}

fn slow_stop(part: &str, took: Duration) -> Option<String> {
    (took > STOP).then(|| format!("slow stop: {part} {} ms", took.as_millis()))
}

impl Held {
    fn line(&self) -> Option<String> {
        (self.whole > LONG).then(|| {
            format!(
                "long write: {} write lock held {} ms, {} of them for the commit, by {}; {} rows written",
                self.store.file_name(),
                self.whole.as_millis(),
                self.commit.as_millis(),
                self.kind,
                self.rows
            )
        })
    }
}

#[test]
fn only_what_took_long_has_a_line() {
    let ms = Duration::from_millis;
    assert_eq!(slow("opening store.sqlite", LONG), None);
    assert_eq!(
        slow("opening store.sqlite", ms(301)).unwrap(),
        "slow start: opening store.sqlite 301 ms"
    );
    assert_eq!(slow_stop("closing store.sqlite", STOP), None);
    assert_eq!(
        slow_stop("closing store.sqlite", ms(251)).unwrap(),
        "slow stop: closing store.sqlite 251 ms"
    );
    let mut held = Held {
        store: StoreKind::Main,
        kind: "ledger",
        whole: LONG,
        commit: ms(290),
        rows: 7,
    };
    assert_eq!(held.line(), None);
    held.whole = ms(980);
    assert_eq!(
        held.line().unwrap(),
        "long write: store.sqlite write lock held 980 ms, 290 of them for the commit, by ledger; 7 rows written"
    );
}
