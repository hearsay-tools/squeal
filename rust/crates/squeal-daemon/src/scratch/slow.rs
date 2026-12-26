//! What took long while a daemon started, and each write that held a store for
//! long: one line in the daemon's log, for a person (032-714). No path, name or
//! text of a test is in it.
use super::Scratch;
use squeal_store::StoreKind;
use std::time::{Duration, Instant};

const LONG: Duration = Duration::from_millis(300);

/// The parts of one start, one after the other.
pub(crate) struct Start<'a> {
    scratch: &'a Scratch,
    /// None: the daemon's own, before it serves a worktree.
    worktree: Option<&'a str>,
    began: Instant,
    since: Instant,
}

impl<'a> Start<'a> {
    pub fn new(scratch: &'a Scratch, worktree: Option<&'a str>) -> Self {
        let now = Instant::now();
        Self {
            scratch,
            worktree,
            began: now,
            since: now,
        }
    }

    /// `part` ends here, and the next one begins.
    pub fn done(&mut self, part: &str) {
        let now = Instant::now();
        self.say(part, now - self.since);
        self.since = now;
    }

    /// All parts together, up to here.
    pub fn whole(&self, what: &str) {
        self.say(what, self.began.elapsed());
    }

    fn say(&self, part: &str, took: Duration) {
        if let Some(line) = slow(part, took) {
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
