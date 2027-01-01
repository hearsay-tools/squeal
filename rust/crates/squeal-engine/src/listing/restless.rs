//! 032-1394. Somebody writes all the time in a folder that a test lists. Each
//! new name there would end the listing of all tests, so none could end. After
//! a few moves the folder counts as one that nobody can list: its readers get no
//! key, and the others wait no longer. It is listed again once it stands still.
use super::{
    Listing, Pass,
    inspect::{NOFOLLOW, Root},
    path,
    views::{Directory, Read, bare, try_look},
};
use crate::{paths::PathId, revision::Ledger};
use rustix::fs::{Stat, statat};
use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

/// So many moves in a row hide a folder. Fewer are what an edit brings.
const MOVES: u32 = 3;
/// Two moves with more than this between them are not in a row, or more than a
/// listing takes that they can end.
const PATIENCE_MS: u64 = 2_000;
/// A hidden folder has to stand still for so long, or twice the longest time
/// between two of its moves. Each time it is hidden again soon it is twice that.
const STILL_MS: u64 = 1_000;
const LONGEST_MS: u64 = 30_000;

#[derive(Default)]
pub(super) struct Restless(BTreeMap<Directory, Folder>);

struct Folder {
    /// How it was last found. None if it moved while it was read.
    seen: Option<Read>,
    moves: u32,
    /// The last one, and the longest time between two.
    last: u64,
    gap: u64,
    hidden: bool,
    pause: u64,
    /// When it was last listed again.
    freed: Option<u64>,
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
            last: now,
            gap: 0,
            hidden: false,
            pause: 0,
            freed: None,
        }
    }
    fn due(&self) -> u64 {
        self.last.saturating_add(self.pause)
    }
    /// Has it stood still for long enough?
    fn still(&self, read: Option<&Read>, now: u64) -> bool {
        read.is_some() && read == self.seen.as_ref() && now >= self.due()
    }
    /// One that is not hidden moved.
    fn moved(&mut self, now: u64, patience: u64) {
        let gap = now.saturating_sub(self.last);
        if self.moves == 0 || gap > patience {
            (self.moves, self.gap) = (0, 0);
        } else {
            self.gap = self.gap.max(gap);
        }
        self.moves += 1;
        if self.moves < MOVES {
            return;
        }
        let again = (self.freed).is_some_and(|at| now.saturating_sub(at) < LONGEST_MS);
        let longer = if again { 2 * self.pause } else { 0 };
        self.pause = (2 * self.gap).max(STILL_MS).max(longer).min(LONGEST_MS);
        self.hidden = true;
    }
    fn free(&mut self, now: u64) {
        (self.hidden, self.freed) = (false, Some(now));
        (self.moves, self.gap) = (0, 0);
    }
}

impl Restless {
    pub fn hides(&self, dir: Directory) -> bool {
        self.0.get(&dir).is_some_and(|f| f.hidden)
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
        (patience, lost): (u64, u64),
        mut own: impl FnMut(&Path) -> bool,
    ) {
        let frees = std::mem::take(&mut self.frees);
        let folders = &mut self.restless.0;
        let freed = &mut self.freed;
        for Found { dir, read } in std::mem::take(&mut pass.observed.found) {
            let folder = folders.entry(dir).or_insert_with(|| Folder::new(now));
            if folder.hidden && frees && folder.still(read.as_ref(), now) {
                folder.free(now);
                freed.extend(dir);
            }
            // A look that was not accepted finds the same move again.
            if read.is_some() && read == folder.seen {
                continue;
            }
            folder.seen = read;
            let name = |dir| Some(path(bare(ledger, dir).ok()?.as_bytes()));
            if !folder.hidden && !name(dir).is_some_and(&mut own) {
                folder.moved(now, patience.max(PATIENCE_MS) + lost);
            }
            folder.last = now;
        }
        let views = &pass.observed.views;
        folders.retain(|dir, f| {
            views.contains_key(dir) && (f.hidden || now.saturating_sub(f.last) < 2 * LONGEST_MS)
        });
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
    /// The folders that are listed again since this was asked last.
    pub(crate) fn take_freed(&mut self) -> Vec<PathId> {
        std::mem::take(&mut self.freed)
    }
    /// The next look has not been told of all that came.
    pub(crate) fn doubt_files(&mut self) {
        self.doubts_files = true;
    }

    /// When to ask `stands_again`.
    pub(crate) fn restless_due(&self) -> u64 {
        let hidden = self.restless.0.values().filter(|f| f.hidden);
        hidden.map(Folder::due).min().unwrap_or(u64::MAX)
    }

    /// Whether a look would list one of the hidden folders again. No event tells
    /// of a name that git ignores, or of one that does not come.
    pub(crate) fn stands_again(&mut self, ledger: &Ledger, now: u64) -> io::Result<bool> {
        if now < self.restless_due() {
            return Ok(false);
        }
        let root = Root::open(&self.repo.root)?;
        let mut again = false;
        for (&dir, folder) in &mut self.restless.0 {
            if !folder.hidden || now < folder.due() {
                continue;
            }
            let read = now_read(&root, bare(ledger, dir)?)?;
            if folder.still(read.as_ref(), now) {
                again = true;
            } else {
                (folder.seen, folder.last) = (read, now);
            }
        }
        Ok(again)
    }
}

#[cfg(test)]
mod tests;
