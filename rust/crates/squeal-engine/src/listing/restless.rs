//! 032-1394. Somebody writes all the time in a folder that a test lists. Each
//! new name there would end the listing of all tests, so none could end. After
//! a few that did so the folder counts as one that nobody can list: its readers
//! get no key, and the others wait no longer. It is listed again once it stands
//! still.
mod rests;

use super::{
    Listing, Pass,
    inspect::{NOFOLLOW, Root},
    path,
    views::{Directory, Read, bare, try_look},
};
use crate::revision::Ledger;
use rustix::fs::{Stat, statat};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

/// So many moves in a row that each cost somebody hide a folder, for it could go
/// on like this: each ended a listing, or came into the look for an edit or for a
/// run that ended. One that nobody waits for costs nobody.
const CUTS: u32 = 3;
/// So many in a row are no edits any more, and each costs a listing.
const MOVES: u32 = 12;
/// Two moves with more than this between them are not in a row, or more than a
/// listing takes that they can end.
const PATIENCE_MS: u64 = 2_000;
/// A hidden folder has to stand still for so long, or twice the longest time
/// between two of its moves. Each time it is hidden again soon it is twice that.
const STILL_MS: u64 = 1_000;
const LONGEST_MS: u64 = 30_000;
/// A long pause begins with the last move, so a hidden folder is looked at more
/// often than it could be listed again.
const LOOK_MS: u64 = 4_000;
/// So much later than its pause a move can be found that came before a request.
const FOUND: Duration = Duration::from_secs(2);

#[derive(Default)]
pub(super) struct Restless(BTreeMap<Directory, Folder>);

struct Folder {
    /// How it was last found. None if it moved while it was read.
    seen: Option<Read>,
    moves: u32,
    /// Those of them that cost somebody.
    cuts: u32,
    /// The last one, and the longest time between two.
    last: u64,
    last_at: Instant,
    gap: u64,
    hidden: bool,
    pause: u64,
    /// When `stands_again` last looked at it, or it was hidden.
    checked: u64,
    /// When it was last listed again.
    freed: Option<u64>,
    probe: Option<rests::Probe>,
    /// How often in a row it was hidden because its tests rested.
    rounds: u32,
    /// It has not moved since it was listed again.
    untouched: bool,
}

/// A folder that moved, or that is hidden, as a look found it.
pub(super) struct Found {
    dir: Directory,
    read: Option<Read>,
}

impl Found {
    pub fn new(dir: Directory, read: Read) -> Self {
        let read = Some(read);
        Self { dir, read }
    }
}

impl Folder {
    fn new(now: u64) -> Self {
        Self {
            seen: None,
            moves: 0,
            cuts: 0,
            last: now,
            last_at: Instant::now(),
            gap: 0,
            hidden: false,
            pause: 0,
            checked: now,
            freed: None,
            probe: None,
            rounds: 0,
            untouched: false,
        }
    }
    /// It can be listed again then.
    fn due(&self) -> u64 {
        self.last.saturating_add(self.pause)
    }
    /// The next look at a hidden one.
    fn look_at(&self) -> u64 {
        self.due().min(self.checked.saturating_add(LOOK_MS))
    }
    /// A move was found.
    fn found(&mut self, now: u64) {
        (self.last, self.last_at) = (now, Instant::now());
    }
    /// Has it stood still for long enough?
    fn still(&self, read: Option<&Read>, now: u64) -> bool {
        read.is_some() && read == self.seen.as_ref() && now >= self.due()
    }
    /// One that is not hidden moved. `cut`: it cost somebody.
    fn moved(&mut self, now: u64, patience: u64, cut: bool) {
        let gap = now.saturating_sub(self.last);
        if self.moves == 0 || gap > patience {
            (self.moves, self.cuts, self.gap) = (0, 0, 0);
        } else {
            self.gap = self.gap.max(gap);
        }
        self.moves += 1;
        self.cuts += u32::from(cut);
        if self.cuts < CUTS && self.moves < MOVES {
            return;
        }
        let again = (self.freed).is_some_and(|at| now.saturating_sub(at) < LONGEST_MS);
        let longer = if again { 2 * self.pause } else { 0 };
        self.pause = (2 * self.gap).max(STILL_MS).max(longer).min(LONGEST_MS);
        (self.hidden, self.checked) = (true, now);
    }
    /// One that is listed again is known for as long as it was hidden.
    fn matters(&self, now: u64) -> bool {
        let since = now.saturating_sub(self.last.max(self.freed.unwrap_or(0)));
        self.hidden || since < 2 * LONGEST_MS || self.remembers(since)
    }
    fn free(&mut self, now: u64) {
        (self.hidden, self.freed, self.untouched) = (false, Some(now), true);
        (self.moves, self.cuts, self.gap) = (0, 0, 0);
    }
}

impl Restless {
    pub fn hides(&self, dir: Directory) -> bool {
        self.0.get(&dir).is_some_and(|f| f.hidden)
    }

    /// A request waits for the folders of a test that are hidden, as they can
    /// stand still from now on, but not for a program that goes on. So only one
    /// that is no older than this waits: no move was found since it came.
    pub fn patience(&self, lists: impl Fn(Directory) -> bool) -> Option<Duration> {
        let hidden = self.0.iter().filter(|(dir, f)| f.hidden && lists(**dir));
        let waits = |f: &Folder| f.last_at.elapsed() + Duration::from_millis(f.pause) + FOUND;
        hidden.map(|(_, f)| waits(f)).min()
    }

    /// What a look shows of a hidden folder, and how it is.
    pub fn shown(
        &self,
        root: &Root,
        name: &str,
        dir: Directory,
        now: Option<u64>,
    ) -> io::Result<(Read, Found)> {
        let read = now_read(root, name)?;
        let free = now.is_some_and(|now| self.0[&dir].still(read.as_ref(), now));
        let shown = read.clone().filter(|_| free);
        Ok((shown.unwrap_or_else(Read::unlisted), Found { dir, read }))
    }
}

/// None if it moves while it is read.
fn now_read(root: &Root, name: &str) -> io::Result<Option<Read>> {
    match try_look(root, name) {
        Ok((read, _)) => Ok(Some(read)),
        Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(None),
        Err(e) => Err(e),
    }
}

impl Listing {
    /// For the next look only: a folder that stands still may be listed again.
    /// That is a move, so it has to wait while a listing is under way.
    pub(crate) fn set_frees(&mut self, frees: bool) {
        self.frees = frees;
    }

    /// After a look that succeeded, accepted or not. `own`: a run can have moved
    /// this folder itself, which keeps its result (032-1318), so that is no move
    /// of somebody else.
    pub(crate) fn note_moves(
        &mut self,
        ledger: &Ledger,
        pass: &mut Pass,
        now: u64,
        (patience, lost, cut): (u64, u64, bool),
        mut own: impl FnMut(&Path) -> bool,
    ) {
        let frees = std::mem::take(&mut self.frees);
        let folders = &mut self.restless.0;
        for Found { dir, read } in std::mem::take(&mut pass.observed.found) {
            let folder = folders.entry(dir).or_insert_with(|| Folder::new(now));
            if folder.hidden && frees && folder.still(read.as_ref(), now) {
                folder.free(now);
            }
            // A look that was not accepted finds the same move again.
            if read.is_some() && read == folder.seen {
                continue;
            }
            folder.seen = read;
            let name = |dir| Some(path(bare(ledger, dir).ok()?.as_bytes()));
            if !folder.hidden {
                let own = name(dir).is_some_and(&mut own);
                folder.touched(own);
                if !own {
                    folder.moved(now, patience.max(PATIENCE_MS) + lost, cut);
                }
            }
            folder.found(now);
        }
        let views = &pass.observed.views;
        folders.retain(|dir, f| views.contains_key(dir) && f.matters(now));
    }

    /// A look compares the folders that it came through with what they were. Of
    /// a hidden one only that it is the same folder.
    pub(super) fn restless_now(
        &self,
        root: &Root,
        ledger: &Ledger,
    ) -> io::Result<Vec<(PathBuf, Stat)>> {
        let mut now = vec![];
        for (&dir, _) in self.restless.0.iter().filter(|(_, f)| f.hidden) {
            let name = bare(ledger, dir)?;
            if let Ok(stat) = statat(&root.fd, name, NOFOLLOW) {
                now.push((name.into(), stat));
            }
        }
        Ok(now)
    }

    /// Is this a name in a hidden folder that no key and no list of git has? It
    /// can be news for those that list the folder, and they wait.
    pub(crate) fn rustles(&self, ledger: &Ledger, name: &Path) -> bool {
        let id = ledger.paths().lookup(name.as_os_str().as_encoded_bytes());
        let known = id.is_some_and(|id| ledger.record(id).is_some() || self.exact(id));
        let rules = (name.file_name()).is_some_and(|n| n == ".git" || n == ".gitignore");
        !known && !rules && self.is_hidden_in(ledger, name)
    }
    /// Is this in a hidden folder?
    pub(super) fn is_hidden_in(&self, ledger: &Ledger, name: &Path) -> bool {
        name.ancestors().skip(1).any(|dir| {
            let dir = ledger.paths().lookup(dir.as_os_str().as_encoded_bytes());
            dir.is_some() && self.restless.hides(dir)
        })
    }
    /// For how long a request waits for the hidden folders that a test lists.
    pub(crate) fn patience(&self, lists: impl Fn(Directory) -> bool) -> Option<Duration> {
        self.restless.patience(lists)
    }
    /// Somebody asks for results, of whichever test.
    pub(crate) fn asks(&mut self) {
        self.restless.0.values_mut().for_each(Folder::asked);
    }
    /// The next look has not been told of all that came.
    pub(crate) fn doubt_files(&mut self) {
        self.doubts_files = true;
    }

    /// When to ask `stands_again` and `moves_alone`.
    pub(crate) fn restless_due(&self) -> u64 {
        let due = |f: &Folder| match &f.probe {
            _ if f.hidden => Some(f.look_at()),
            probe => probe.as_ref().map(|p| p.at()),
        };
        self.restless
            .0
            .values()
            .filter_map(due)
            .min()
            .unwrap_or(u64::MAX)
    }

    /// Whether a look would list one of the hidden folders again. No event tells
    /// of a name that git ignores, or of one that does not come.
    pub(crate) fn stands_again(&mut self, ledger: &Ledger, now: u64) -> io::Result<bool> {
        let mut hidden = self.restless.0.values().filter(|f| f.hidden);
        if !hidden.any(|f| now >= f.look_at()) {
            return Ok(false);
        }
        let root = Root::open(&self.repo.root)?;
        let mut again = false;
        for (&dir, folder) in &mut self.restless.0 {
            if !folder.hidden || now < folder.look_at() {
                continue;
            }
            folder.checked = now;
            let read = now_read(&root, bare(ledger, dir)?)?;
            if folder.still(read.as_ref(), now) {
                again = true;
            } else if read.is_none() || read != folder.seen {
                folder.seen = read;
                folder.found(now);
            }
        }
        Ok(again)
    }
}

#[cfg(test)]
mod tests;
