//! 032-1394. Somebody writes all the time in a folder that a test lists. Each
//! new name there would end the listing of all tests, so none could end. Once
//! that has held somebody up for ten seconds, with no result meanwhile, the folder
//! counts as one that nobody can list: its readers get no key, and the others wait
//! no longer. It is listed again as soon as it stands still.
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

/// So long a folder holds somebody up before it is hidden: each look that it
/// ended was for a listing, an edit or a run that ended, and no result was saved
/// or was good again.
/// A build that ends sooner hides nothing, and who waits has the answer as soon as it
/// has ended.
const HELD_MS: u64 = 10_000;
/// Two moves with more than this between them are not in a row, or more than a
/// listing takes that they can end.
const PATIENCE_MS: u64 = 2_000;
/// A hidden folder is listed again once it has stood still for so long, or for
/// twice the longest time that it did so between two moves, but at most for `MOST_STILL_MS`.
const STILL_MS: u64 = 200;
const MOST_STILL_MS: u64 = 1_000;
/// For a folder that a run may have left somebody behind in, see `rests.rs`.
const LONGEST_MS: u64 = 30_000;
/// The looks at a watched folder: one directory each, and no listing. Who asks, or
/// has just lost the folder, sees the end at once.
const LOOK_MS: u64 = 50;
const LATER_MS: u64 = 500;
const EAGER_MS: u64 = 60_000;
/// Who waits asks again within this time.
const ASKED_MS: u64 = 500;
/// The pause is no shorter than so many times the last look: a folder with 20,000
/// names takes 8 ms.
const SHARE: u64 = 50;

#[derive(Default)]
pub(super) struct Restless(BTreeMap<Directory, Folder>);

struct Folder {
    /// How it was last found. None if it moved while it was read.
    seen: Option<Read>,
    /// The first of the moves in a row that cost somebody.
    from: Option<u64>,
    /// The last move, and the longest time without one while it was watched.
    last: u64,
    gap: u64,
    hidden: bool,
    /// Its tests rest until it stands still. It is listed as any other.
    awaited: bool,
    /// It moved then, and no look was told.
    news: bool,
    /// It has to stand still for no less than this.
    least: u64,
    /// When `stand_still` last looked at it, or that began, and how long it took.
    checked: u64,
    took: Duration,
    /// When that began, or somebody asked.
    eager: u64,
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
    /// The look listed a hidden one again. At its end the folder can have stood still
    /// for long enough though it had not when the look came there.
    again: bool,
}

impl Found {
    pub fn new(dir: Directory, read: Read) -> Self {
        Self {
            dir,
            read: Some(read),
            again: false,
        }
    }
}

impl Folder {
    fn new(now: u64) -> Self {
        Self {
            seen: None,
            from: None,
            last: now,
            gap: 0,
            hidden: false,
            awaited: false,
            news: false,
            least: 0,
            checked: now,
            took: Duration::ZERO,
            eager: now,
            freed: None,
            probe: None,
            rounds: 0,
            untouched: false,
        }
    }
    /// The looks tell when it stands still.
    fn watched(&self) -> bool {
        self.hidden || self.awaited
    }
    /// It stands still then, if nothing moves.
    fn due(&self) -> u64 {
        let still = (2 * self.gap).clamp(STILL_MS, MOST_STILL_MS);
        self.last.saturating_add(still.max(self.least))
    }
    /// The next look at a watched one.
    fn look_at(&self) -> u64 {
        let eager = self.checked.saturating_sub(self.eager) < EAGER_MS;
        let pause = if eager { LOOK_MS } else { LATER_MS };
        let pause = pause.max(self.took.as_millis() as u64 * SHARE);
        let next = self.checked.saturating_add(pause);
        // The look that lists it again can be later than it is due.
        if self.due() > self.checked {
            next.min(self.due())
        } else {
            next
        }
    }
    /// Has it stood still for long enough?
    fn still(&self, read: Option<&Read>, now: u64) -> bool {
        read.is_some() && read == self.seen.as_ref() && now >= self.due()
    }
    /// One that is not hidden moved. `cut`: it cost somebody.
    fn moved(&mut self, now: u64, patience: u64, cut: bool) {
        if now.saturating_sub(self.last) > patience {
            self.from = None;
        }
        if !cut {
            return;
        }
        let from = *self.from.get_or_insert(now);
        // One that begins again at once goes on.
        let again = (self.freed).is_some_and(|at| now.saturating_sub(at) < HELD_MS);
        if !again && !self.awaited {
            self.gap = 0;
        }
        if again || now.saturating_sub(from) >= HELD_MS {
            self.hidden = true;
            self.watch(now, 0);
        }
    }
    fn watch(&mut self, now: u64, least: u64) {
        self.least = least;
        (self.checked, self.eager) = (now, now);
    }
    /// One that is listed again is known for as long as it can matter.
    fn matters(&self, now: u64) -> bool {
        let since = now.saturating_sub(self.last.max(self.freed.unwrap_or(0)));
        self.watched() || since < 2 * LONGEST_MS || self.remembers(since)
    }
    fn free(&mut self, now: u64) {
        if std::mem::take(&mut self.hidden) {
            self.freed = Some(now);
        }
        (self.awaited, self.news, self.untouched) = (false, false, true);
        self.from = None;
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
        let again = now.is_some_and(|now| self.0[&dir].still(read.as_ref(), now));
        let shown = read.clone().filter(|_| again);
        let found = Found { dir, read, again };
        Ok((shown.unwrap_or_else(Read::unlisted), found))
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
        self.frees = false;
        let folders = &mut self.restless.0;
        folders.values_mut().for_each(|f| f.news = false);
        for Found { dir, read, again } in std::mem::take(&mut pass.observed.found) {
            let folder = folders.entry(dir).or_insert_with(|| Folder::new(now));
            if again {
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
            folder.last = now;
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
    /// A test has no key or rests because somebody writes in this folder, which it
    /// lists. Or it has just begun to rest, and the looks will soon tell whether
    /// somebody does. `None`: only those that are hidden.
    pub(crate) fn hidden_of<'a>(
        &self,
        ledger: &'a Ledger,
        now: Option<u64>,
        lists: impl Fn(Directory) -> bool,
    ) -> Option<&'a str> {
        let folders = self.restless.0.iter();
        let waits = |f: &Folder, now| f.awaited || f.in_doubt(now);
        let mut held = folders.filter(|(_, f)| f.hidden || now.is_some_and(|now| waits(f, now)));
        let (dir, _) = held.find(|(dir, _)| lists(**dir))?;
        let name = bare(ledger, *dir).ok()?;
        Some(if name.is_empty() { "." } else { name })
    }
    /// Somebody asks for results, of whichever test.
    pub(crate) fn asks(&mut self, now: u64) {
        let folders = self.restless.0.values_mut();
        folders.for_each(|f| f.asked(now));
    }
    /// A test that lists these has a result. So nobody is held up without end.
    pub(crate) fn rests_no_more(&mut self, lists: impl Fn(Directory) -> bool) {
        for (&dir, folder) in &mut self.restless.0 {
            folder.from = None;
            if lists(dir) {
                folder.rounds = 0;
            }
        }
    }
    /// Does a folder move in a row that can hide it?
    pub(crate) fn holds_up(&self) -> bool {
        let mut folders = self.restless.0.values();
        folders.any(|f| f.from.is_some() && !f.hidden)
    }
    /// A test that lists these has a result that is good again.
    pub(crate) fn answers(&mut self, lists: impl Fn(Directory) -> bool) {
        for (&dir, folder) in &mut self.restless.0 {
            if folder.from.is_some() && lists(dir) {
                folder.from = None;
            }
        }
    }
    /// The next look has not been told of all that came.
    pub(crate) fn doubt_files(&mut self) {
        self.doubts_files = true;
    }

    /// When to ask `stand_still` and `looked_twice`.
    pub(crate) fn restless_due(&self) -> u64 {
        let due = |f: &Folder| match &f.probe {
            _ if f.watched() => Some(f.look_at()),
            probe => probe.as_ref().map(|p| p.at()),
        };
        self.restless
            .0
            .values()
            .filter_map(due)
            .min()
            .unwrap_or(u64::MAX)
    }

    /// Somebody waits now for a test that waits for such a folder, and it has moved since
    /// the last look. It can be as it was when that test ran. Who asked again instead
    /// of waiting would have such a look.
    pub(crate) fn has_news(&self, now: u64) -> bool {
        let waits = |f: &Folder| f.news && !f.hidden && now.saturating_sub(f.eager) < ASKED_MS;
        self.restless.0.values().any(waits)
    }

    /// The watched folders that stand still, which a look has to tell. It lists those
    /// again that are hidden. No event tells of a name that git ignores, or of one
    /// that does not come.
    pub(crate) fn stand_still(&mut self, ledger: &Ledger, now: u64) -> io::Result<Vec<Directory>> {
        let mut watched = self.restless.0.values().filter(|f| f.watched());
        if !watched.any(|f| now >= f.look_at()) {
            return Ok(vec![]);
        }
        let root = Root::open(&self.repo.root)?;
        let mut still = vec![];
        for (&dir, folder) in &mut self.restless.0 {
            if !folder.watched() || now < folder.look_at() {
                continue;
            }
            let began = Instant::now();
            let read = now_read(&root, bare(ledger, dir)?)?;
            folder.took = began.elapsed();
            if folder.still(read.as_ref(), now) {
                still.push(dir);
                if !folder.hidden {
                    folder.free(now);
                }
            } else if read.is_none() || read != folder.seen {
                folder.seen = read;
                let stood = folder.checked.saturating_sub(folder.last);
                (folder.gap, folder.last) = (folder.gap.max(stood), now);
                folder.news = folder.awaited;
            }
            folder.checked = now;
        }
        Ok(still)
    }
}

#[cfg(test)]
mod tests;
