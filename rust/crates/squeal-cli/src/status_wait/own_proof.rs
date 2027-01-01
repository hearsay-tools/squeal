//! 032-1395: the result of a named test file counts while others land.
//!
//! A look proves the whole worktree by asking whether anything moved since it
//! began. Each result of any other file moves the counts and the marker of the
//! store, so beside many tests no look proved anything until the last had ended.
//! Here the daemon is asked about the named files themselves, after the store was
//! read: once it has compared what it lists with the disk, it says the key and the
//! verdict that it has for each. If the store's rows say the same, before and after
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

/// So long a wait lets these comparisons take, all together. With a tree that needs
/// more, it answers as before this question was there.
const MOST_TIME: Duration = Duration::from_millis(500);

/// The question of one wait. It compares the whole tree, so it ends a wait and is
/// no part of each look.
pub(super) struct Ask {
    left: Duration,
    /// The rows that the daemon did not confirm, and the revision at which they were
    /// read. It is not asked again about them.
    denied: (i64, Vec<String>),
}

impl Ask {
    pub fn new() -> Self {
        Self {
            left: MOST_TIME,
            denied: (0, vec![]),
        }
    }
    /// The daemon's answer, if it confirms the named files of this look. `ask` has to answer
    /// by the time that it gets. Before the end `by` of the wait that is half of what
    /// is left: one more look, by the rule from before, has to fit after it.
    pub fn proves(
        &mut self,
        look: &Look<'_>,
        by: Instant,
        ask: impl FnOnce(Instant) -> io::Result<Value>,
    ) -> Option<Value> {
        let rows = (n(&look.status["revision"]), look.selected.rows.clone());
        if self.left.is_zero() || !look.agrees() || rows == self.denied {
            return None;
        }
        let began = Instant::now();
        let rest = by.saturating_duration_since(began);
        let now = ask(began + self.left.min(rest / 2));
        self.left = self.left.saturating_sub(began.elapsed());
        // Another reader's comparison can go on, and then it refuses.
        let now = now.ok()?;
        let told = look.told(&now);
        if !told && still(&now) {
            self.denied = rows;
        }
        told.then_some(now)
    }
}

/// What one look read and was told, in this order.
pub(super) struct Look<'a> {
    pub observation: &'a Value,
    pub selected: &'a Selection,
    pub status: &'a Value,
}

impl Look<'_> {
    /// Whether the named files have their results, and nothing but other files is in
    /// the way: then the question is worth its comparison.
    pub fn agrees(&self) -> bool {
        let Self {
            observation: obs,
            selected: sel,
            status,
        } = self;
        still(obs)
            && sel.listed(status)
            && !yes(&status["runnerPartPending"])
            && list(&status["holds"]).is_empty()
            && sel.holds == [None, None]
            && sel.unseen.is_empty()
            && sel.unmatched.is_empty()
            && sel.unanswered.is_empty()
            && !sel.rows.is_empty()
            && sel.rows.len() == sel.files.len()
            && sel.files.iter().all(|f| open(f, status))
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
    let not = ["quiet", "conflict", "held", "problem", "unsatisfiable"];
    yes(&obs["ready"]) && !not.iter().any(|k| yes(&obs[*k]))
}

/// A named file with a verdict at its key, which the printed status has too. One
/// without a key is left to a look at the whole, and so is one that a source or a
/// folder selects as well: nothing here proves that these select no other.
fn open(f: &File, status: &Value) -> bool {
    let file = &f.row.test_file;
    let failed = list(&status["knownFailures"]).iter().any(|failure| {
        let c = &failure["check"];
        failure["validity"] == "current"
            && c["kind"] != "setup"
            && c["project"] == file.project.as_str()
            && c["testPath"] == file.path.as_str()
    });
    f.named
        && !f.source
        && !f.folder
        && !f.told
        && f.state == Validity::Current
        && f.row.key.is_some()
        && f.verdict.is_some()
        && failed == (f.verdict == Some("fail"))
}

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
    /// a name is more than one file or there are too many.
    pub(super) fn rows(
        &self,
        db: &Snapshot<'_>,
        files: &[File],
    ) -> Result<Vec<String>, StoreError> {
        if files.len() > by_name::MOST || !files.iter().all(|f| f.named) {
            return Ok(vec![]);
        }
        files.iter().map(|f| self.row(db, f)).collect()
    }
    fn row(&self, db: &Snapshot<'_>, f: &File) -> Result<String, StoreError> {
        let file = &f.row.test_file;
        let at = (self.id.as_str(), file.project.as_str(), file.path.as_str());
        let read = |sql: &str| {
            let mut read = db.connection().prepare(sql)?;
            squeal_states::last_run_sum(read.query(at)?)
        };
        let all = [KEY, CLASSES, squeal_states::LAST_RUN_ROWS].map(read);
        let all: Result<Vec<_>, _> = all.into_iter().collect();
        all.map(|rows| rows.join(" ")).map_err(|e| db.error(e))
    }

    /// Whether the store and the disk have of the named files what this look read,
    /// though the store moved for others. What came after `now`, the daemon's answer, is
    /// an edit of anything.
    pub fn stands(&self, cut: &Selection, now: &Value) -> bool {
        let rows = || {
            self.now(|db| self.rows(db, &cut.files))
                .is_ok_and(|now| now == cut.rows)
        };
        self.moved_on(cut, now) == Some(false) && rows()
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
mod tests;
