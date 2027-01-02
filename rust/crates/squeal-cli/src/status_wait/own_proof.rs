//! 032-1395: the result of a named test file counts while others land.
//!
//! A look proves the whole worktree by asking whether anything moved since it
//! began. Each result of any other file moves the counts and the marker of the
//! store, so beside many tests no look proved anything until the last had ended.
//! Here the daemon is asked about the selected files themselves, after the store was
//! read: once it has compared what it lists with the disk, it says the key and the
//! verdict that it has for each. Of a source or a folder it says which files these
//! select at that moment (032-1396). If the store's rows say the same, before and after
//! that, they are this moment's results, whatever the other files do.
//!
//! An edit meanwhile is no reason to start again (032-1396): with each one that the
//! daemon takes in, all its keys are void until it has made all of them anew. So the
//! key in its answer says what the test reads now, at whatever revision, and the same
//! key in the store has the result for that.
use super::*;
use selection::File;
use squeal_store::{Snapshot, StoreError};
use std::io;

/// So long the first comparisons of a wait take, all together. Then it answers as
/// before this question was there, until the next of these.
const ROUND: Duration = Duration::from_millis(500);

/// The pause after a round, in rounds: the daemon starts no run while it compares,
/// and the others have to go on.
const PAUSE: u32 = 3;

/// So long a look waits for the list that an edit began. A longer one is left to the
/// next look.
pub(super) const MOST_LISTING: Duration = Duration::from_secs(2);

/// Between two looks at a daemon that lists the files anew. No comparison takes less.
pub(super) const AGAIN: Duration = Duration::from_millis(10);

/// The question of one wait. It compares the whole tree, so it ends a wait and is
/// no part of each look.
pub(super) struct Ask {
    left: Duration,
    /// How long one round is. One comparison of a large tree can need more than the first.
    round: Duration,
    /// When the next begins, once nothing is left of this one.
    next: Instant,
    /// The rows that the daemon did not confirm, and the revision at which they were
    /// read. It is not asked again about them.
    denied: (i64, Vec<String>),
}

impl Ask {
    pub fn new() -> Self {
        Self {
            left: ROUND,
            round: ROUND,
            next: Instant::now(),
            denied: (0, vec![]),
        }
    }
    pub fn state(&self) -> String {
        format!("{} {:?}", self.left.as_millis(), self.denied.0)
    }
    /// The daemon's answer, if it confirms the named files of this look. `ask` has to answer
    /// by the time that it gets. Before the end `by` of the wait that is half of what
    /// is left: one more look, by the rule from before, has to fit after it. `listed`
    /// waits at most so long until the daemon has a whole list.
    pub fn proves(
        &mut self,
        look: &Look<'_>,
        by: Instant,
        mut listed: impl FnMut(Instant) -> bool,
        mut ask: impl FnMut(Instant) -> io::Result<Value>,
    ) -> Option<Value> {
        let rows = (n(&look.status["revision"]), look.selected.rows.clone());
        if !look.agrees() || rows == self.denied {
            return None;
        }
        let now = Instant::now();
        if self.left.is_zero() {
            if now < self.next {
                return None;
            }
            self.left = self.round;
        }
        let half = now + by.saturating_duration_since(now) / 2;
        let end = half.min(now + MOST_LISTING);
        let now = loop {
            // What was read stays good while the daemon lists the files anew after an
            // edit, and to wait for that compares nothing.
            if !listed(end) {
                return None;
            }
            let began = Instant::now();
            let whole = self.left == self.round && began + self.round <= half;
            let now = ask(half.min(began + self.left));
            self.left = self.left.saturating_sub(began.elapsed());
            super::sq_trace(&format!("  ask {:?} took {} left {}", now.as_ref().map(|v| (yes(&v["ready"]), v["named"].clone().to_string().chars().take(150).collect::<String>())).map_err(|e| e.kind()), began.elapsed().as_millis(), self.left.as_millis()));
            if self.left < AGAIN {
                self.left = Duration::ZERO;
                self.next = Instant::now() + self.round * PAUSE;
                if whole && now.is_err() {
                    self.round *= 2;
                }
            }
            match now {
                Ok(now) => break now,
                // It saw another edit, or another reader's comparison goes on.
                Err(e)
                    if e.kind() == io::ErrorKind::WouldBlock
                        && !self.left.is_zero()
                        && Instant::now() + AGAIN < end =>
                {
                    std::thread::sleep(AGAIN)
                }
                Err(_) => return None,
            }
        };
        let told = look.told(&now);
        // Of a source whose tests it does not know now it says nothing.
        if !told && still(&now) && !now["named"].is_null() {
            self.denied = rows;
        }
        told.then_some(now)
    }
}

/// What one look read and was told, in this order.
pub(super) struct Look<'a> {
    pub selected: &'a Selection,
    pub status: &'a Value,
}

impl Look<'_> {
    /// Whether the named files have their results, and nothing but other files is in
    /// the way: then the question is worth its comparison.
    pub fn agrees(&self) -> bool {
        let Self {
            selected: sel,
            status,
        } = self;
        (self.listed() || !sel.failed)
            && list(&status["holds"]).is_empty()
            && sel.holds == [None, None]
            && sel.told_by(status)
            && sel.unseen.is_empty()
            && sel.unmatched.is_empty()
            && sel.hits.iter().all(|hit| !hit.is_empty())
            && sel.not_run.is_empty()
            && !sel.rows.is_empty()
            && sel.rows.len() == sel.files.len()
            && sel.files.iter().all(|f| open(f, status))
    }

    /// Whether the status was read beside a whole list. If not, the answer is about the
    /// selected files alone. A runner that failed can have more of them.
    pub fn listed(&self) -> bool {
        self.selected.listed(self.status) && !yes(&self.status["runnerPartPending"])
    }

    /// Whether `now`, the daemon's answer about the named files, says of each what
    /// the store said.
    pub fn told(&self, now: &Value) -> bool {
        let files = &self.selected.files;
        let named = list(&now["named"]);
        // One row for each on both sides, so no project is left out on either.
        still(now) && named.len() == files.len() && files.iter().all(|f| says(named, f))
    }
}

/// A whole list, with nothing in its way.
fn still(obs: &Value) -> bool {
    yes(&obs["ready"]) && !stopped(obs)
}

/// No list that proves something comes by itself.
pub(super) fn stopped(obs: &Value) -> bool {
    let not = [
        "quiet",
        "conflict",
        "held",
        "problem",
        "unsatisfiable",
        "awaitingInstall",
    ];
    not.iter().any(|k| yes(&obs[*k]))
}

/// A selected file with a verdict at its key, which the printed status has too. One
/// without a key is left to a look at the whole.
fn open(f: &File, status: &Value) -> bool {
    let file = &f.row.test_file;
    let failed = list(&status["knownFailures"]).iter().any(|failure| {
        let c = &failure["check"];
        failure["validity"] == "current"
            && c["kind"] != "setup"
            && c["project"] == file.project.as_str()
            && c["testPath"] == file.path.as_str()
    });
    !f.told
        && f.state == Validity::Current
        && f.row.key.is_some()
        && f.verdict.is_some()
        && failed == (f.verdict == Some("fail"))
}

/// More files than this are left to a look at the whole. The daemon tells no more.
pub(super) const MOST: usize = 500;

/// Whether one of these rows is this file, with its key and its verdict.
pub(super) fn says(named: &[Value], f: &File) -> bool {
    let file = &f.row.test_file;
    let own = named
        .iter()
        .find(|n| n["project"] == file.project.as_str() && n["path"] == file.path.as_str());
    own.is_some_and(|n| {
        let failed = self::n(&n["known"]["fail"]) > 0;
        yes(&n["current"])
            && f.row.key.is_some()
            && n["key"].as_str() == f.row.key.as_deref()
            && failed == (f.verdict == Some("fail"))
    })
}

impl Store {
    /// The rows that the verdicts of these files rest on, one for each file. None, if
    /// one has no verdict yet or they are too many.
    pub(super) fn rows(
        &self,
        db: &Snapshot<'_>,
        files: &[File],
    ) -> Result<Vec<String>, StoreError> {
        if files.len() > MOST || !files.iter().all(|f| f.state == Validity::Current) {
            return Ok(vec![]);
        }
        let read = || {
            let [mut a, mut b, mut c] = [
                db.connection().prepare(KEY)?,
                db.connection().prepare(CLASSES)?,
                db.connection().prepare(squeal_states::LAST_RUN_ROWS)?,
            ];
            let row = |f: &File| {
                let file = &f.row.test_file;
                let at = (self.id.as_str(), file.project.as_str(), file.path.as_str());
                let mut all = vec![];
                for read in [&mut a, &mut b, &mut c] {
                    all.push(squeal_states::last_run_sum(read.query(at)?)?);
                }
                Ok(all.join(" "))
            };
            files.iter().map(row).collect::<rusqlite::Result<_>>()
        };
        read().map_err(|e| db.error(e))
    }

    /// Whether the store and the disk have of the selected files what this look read,
    /// though the store moved for others. What came after `now`, the daemon's answer, is
    /// an edit of anything.
    pub fn stands(&self, cut: &Selection, now: &Value) -> bool {
        let rows = || {
            self.now(|db| self.rows(db, &cut.files))
                .is_ok_and(|now| now == cut.rows)
        };
        // A folder cannot be compared. The daemon has listed what is in it just now.
        let disk = || !cut.disk.contains(&disk::Stamp::Unknown);
        self.moved_on(cut, now).map_or_else(disk, |moved| !moved) && rows()
    }
}

const KEY: &str = "SELECT key,revision,pending FROM test_file_keys
    WHERE worktree_id=? AND project=? AND path=?";
/// What `LAST_RUN_ROWS` leaves out.
const CLASSES: &str = "SELECT s.check_id,s.validity,s.pending_phase
    FROM checks c CROSS JOIN known_states s ON s.worktree_id=? AND s.check_id=c.id
    WHERE c.project=? AND c.test_path=? ORDER BY s.check_id";

#[cfg(test)]
#[path = "own_proof_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
#[path = "own_proof_ask_tests.rs"]
mod ask_tests;
