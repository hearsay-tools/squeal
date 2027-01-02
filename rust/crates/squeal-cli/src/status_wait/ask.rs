//! 011 C15: a single decision at the first synchronized listing. Only the
//! questions to run files sooner can come again (`move_up`), and the one for a
//! file that another worktree runs or was asked to run (032-1223): the wait
//! holds for that, then takes the result from the store or asks a run here.
//! A promotion is not a request record. Only the transaction can give us a run
//! to report.
use super::*;
use one_run::Turn;
use squeal_daemon::socket::Explicit;
use squeal_store::{
    Snapshot, StoreError,
    repos::{PendingPhase, TestFileRef, wait_consumer},
};
use std::collections::HashMap;

pub(super) struct Ask {
    pub file: TestFileRef,
    pub state: &'static str,
    pub outcome: Option<String>,
    pub(super) key: String,
    pub(super) id: String,
}

#[derive(Default)]
pub(super) struct Wait {
    decided: bool,
    /// Every named file without a result had its turn: asked, or never to be.
    settled: bool,
    /// The daemon looked in the store for what these files can take.
    looked: bool,
    /// At these keys a run goes on or is asked for elsewhere.
    joined: Vec<(TestFileRef, String)>,
    /// A row moved before the lock, and no run was asked since.
    moved: bool,
    focused: Vec<TestFileRef>,
    pub committed: Vec<Ask>,
    own: move_up::Own,
    readers: move_up::Readers,
}

impl Wait {
    pub fn observe(&mut self, db: &Snapshot<'_>) -> Result<(), StoreError> {
        if self.committed.is_empty() {
            return Ok(());
        }
        let rows = records::read(db.connection(), "retries").map_err(|e| db.error(e))?;
        let by_id = rows
            .iter()
            .map(|r| (s(&r["id"]), r))
            .collect::<HashMap<_, _>>();
        for ask in &mut self.committed {
            if let Some(row) = by_id.get(ask.id.as_str())
                && let Some(end) = row["end"]["outcome"].as_str()
            {
                ask.outcome = Some(end.into());
            }
        }
        Ok(())
    }
    pub fn holds(&self, f: &selection::File) -> bool {
        if f.left() {
            return false;
        }
        f.state == Validity::Pending
            || (f.state != Validity::Current
                && (self.focused.contains(&f.row.test_file)
                    || self.own.holds(&f.row.test_file)
                    || self.joined.iter().any(|(file, key)| {
                        file == &f.row.test_file && Some(key) == f.row.key.as_ref()
                    })
                    || self.committed.iter().any(|a| {
                        a.outcome.is_none()
                            && a.file == f.row.test_file
                            && Some(&a.key) == f.row.key.as_ref()
                    })))
    }
    /// A mutation (or a race lost at the lock) invalidates the first cut.
    pub fn decide(
        &mut self,
        live: &Live,
        store: &Store,
        selected: &Selection,
        focused: bool,
        end: Instant,
        io: &mut Io<'_>,
    ) -> bool {
        if Instant::now() >= end {
            return false;
        }
        let mut reread = false;
        if !self.decided {
            self.decided = true;
            let own = own(selected, focused).chain(behind_folders(selected));
            self.own = move_up::Own::of(own.cloned().collect());
            self.settled = focused;
        }
        if !self.settled {
            reread = self.record(live, store, selected, end, io);
        }
        let taken = self.own.ask(live, own(selected, focused), end, io);
        reread |= !taken.is_empty();
        if focused {
            self.focused.extend(taken);
        }
        self.readers.ask(live, store, selected, end, io) || reread
    }
    /// Move the readers up from a pass that proved nothing. The daemon does it
    /// only at its own revision and keys, for work still queued, so a stale
    /// request changes nothing. Own files go first: they wait for the decision.
    pub fn move_up_unproven(
        &mut self,
        live: &Live,
        store: &Store,
        selected: &Selection,
        end: Instant,
    ) {
        if self.decided || named(selected).next().is_none() {
            self.readers.ask_unproven(live, store, selected, end);
        }
    }
    /// Whether the wait asked all it will ask at this revision.
    pub fn done(&self, revision: i64) -> bool {
        self.settled && self.own.done() && self.readers.done(revision)
    }
    pub fn unheard(&self, io: &mut Io<'_>) {
        move_up::unheard(&self.own, &self.readers, io);
    }
    /// Stored requests for the named files that nothing else will run. True if
    /// the cut is old now.
    fn record(
        &mut self,
        live: &Live,
        store: &Store,
        selected: &Selection,
        end: Instant,
        io: &mut Io<'_>,
    ) -> bool {
        let candidates = named(selected)
            .filter(|f| {
                !queued(f) && (behind(f) || matches!(f.state, Validity::Stale | Validity::Unknown))
            })
            // One request of each wait at a key, also while it holds for others.
            .filter(|f| !self.asked(f))
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            // One that is queued or runs by now can still end without a result.
            self.settled = self.joined.is_empty();
            return false;
        }
        match self.ask(live, store, &candidates, end, io) {
            Ok(reread) => reread,
            Err(e) => {
                self.settled = true;
                self.joined.clear();
                let _ = writeln!(io.stderr, "Run not asked: {e}");
                false
            }
        }
    }

    fn asked(&self, f: &selection::File) -> bool {
        let mut asks = self.committed.iter();
        // That folder moves the key all the time, and each one would have a run.
        let at = |a: &Ask| behind(f) || Some(&a.key) == f.row.key.as_ref();
        asks.any(|a| a.file == f.row.test_file && at(a))
    }

    fn ask(
        &mut self,
        live: &Live,
        store: &Store,
        candidates: &[&selection::File],
        end: Instant,
        io: &mut Io<'_>,
    ) -> Result<bool, Box<dyn std::error::Error>> {
        let (turns, seen) = one_run::turns(live, store, candidates, end)?;
        let (joined, free): (Vec<_>, Vec<_>) = (candidates.iter().copied().zip(turns))
            .partition(|(_, turn)| matches!(turn, Turn::Elsewhere));
        let at = |f: &selection::File| Some((f.row.test_file.clone(), f.row.key.clone()?));
        let joined: Vec<_> = joined.into_iter().filter_map(|(f, _)| at(f)).collect();
        // What ended elsewhere since the last look may be new to the store.
        self.looked &= joined.len() >= self.joined.len();
        self.joined = joined;
        self.settled = self.joined.is_empty();
        if free.is_empty() {
            return Ok(false);
        }
        let barred = free.iter().all(|(_, turn)| matches!(turn, Turn::Barred));
        let free: Vec<_> = free.into_iter().map(|(f, _)| f).collect();
        if !std::mem::replace(&mut self.looked, true) {
            match live.take_stored(end) {
                // The files are listed once more, and that takes the results.
                Ok(true) => {
                    self.settled = false;
                    return Ok(true);
                }
                Err(e) if move_up::busy(&e) => {
                    (self.looked, self.settled) = (false, false);
                    self.joined.extend(free.into_iter().filter_map(at));
                    return Ok(false);
                }
                // Without an answer the tests run here.
                Ok(false) | Err(_) => (),
            }
        }
        let session = wait_consumer(io.env)
            .session
            .or_else(|| (io.env)("PI_SESSION_ID"))
            .unwrap_or_default();
        let one_run::Recorded {
            asks,
            raced,
            lost,
            moved,
        } = one_run::record(live, store, &free, seen, &session, end)?;
        self.settled &= raced.is_empty();
        self.joined.extend(raced);
        let asked = !asks.is_empty();
        let again = moved && self.moved;
        self.moved = !asked && (self.moved || moved);
        self.committed.extend(asks);
        if asked && let Err(e) = live.explicit(Explicit::Retries, end) {
            let _ = writeln!(
                io.stderr,
                "Run asked: stored, but the daemon did not acknowledge the request: {e}"
            );
        }
        // Another look at once: the cut this was made from is old. But a row
        // can move at each look, so from the second time on `pace` says when.
        // A lost race needs no such limit: each one takes a new request or run
        // of another worktree, and while that goes on the file is `Elsewhere`.
        Ok(asked || !barred && (lost || !again))
    }
}

fn named(selected: &Selection) -> impl Iterator<Item = &selection::File> {
    let named = selected
        .files
        .iter()
        .filter(|f| f.named && !f.left())
        // One of them waits for its group, one has its result, and one has no
        // key that a run could be asked for.
        .filter(|f| {
            use phases::Phase::{Confirms, Due, Folder};
            !matches!(f.live, Some(Due | Confirms | Folder(false)))
        });
    named.filter(|f| f.state != Validity::Current && f.row.key.is_some())
}

/// It waits for a folder, and has a key meanwhile. It can still be lucky: the folder
/// stands still for the time of one run, or it is as it was in an earlier one.
fn behind(f: &selection::File) -> bool {
    f.live == Some(phases::Phase::Folder(true))
}

/// The named files that are queued once nobody writes in a folder that they list
/// (032-1394). Then no edit brings them to the front.
fn behind_folders(selected: &Selection) -> impl Iterator<Item = &TestFileRef> {
    let named = selected.files.iter().filter(|f| f.named);
    let files = named.filter(|f| matches!(f.live, Some(phases::Phase::Folder(_))));
    files.map(|f| &f.row.test_file)
}

/// The clone keeps its queue in memory: a stored row shows no queued phase.
fn queued(f: &selection::File) -> bool {
    f.row.pending == Some(PendingPhase::Queued) || f.live == Some(phases::Phase::Queued)
}

/// The named files a request moves up in the queue, or runs for `--check`.
fn own(selected: &Selection, focused: bool) -> impl Iterator<Item = &TestFileRef> {
    let files = named(selected).filter(move |f| focused || queued(f));
    files.map(|f| &f.row.test_file)
}
