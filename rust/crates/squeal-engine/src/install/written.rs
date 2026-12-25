//! 032-613: which files of a linked folder the runs of the tests write
//! themselves. Such a file is in no key: a run that moves its own key would
//! never have a result. By the folder's real path and for all worktrees of this
//! process, since a run in one writes what the others read. Not saved: the next
//! daemon learns it again.
//!
//! Nobody can see who wrote a file, only when. A folder is `Watched` from the
//! first run that it refused until a run leaves it as it is. Then a file is
//!
//! 1. an input: every file, at first. A change refuses the run it falls in.
//! 2. `written`: it changed in this run and in each since, and never while no
//!    run that uses the folder was open. Runs that follow at once count for
//!    nothing here. After three of them the scheduler makes the test rest for
//!    30 s, then 60 s and so on (`rest.rs`), and starts the rest again if the
//!    folder moves in it.
//! 3. the runs' `own`: it changed in [`RUNS`] runs that each followed
//!    [`QUIET_MS`] or more, and those rests together took [`QUIETER`] times as
//!    long as the runs. A person who saves now and then would have saved in a
//!    rest too. One more run after 30 s of quiet then has the first result.
//!
//! A change while no such run is open is somebody else's: the file is an input
//! again, from (3) as well as from (2). A run that leaves a file as it is takes
//! it from (2) back to (1).
//!
//! What stays wrong: somebody who saves the same file in every run, never
//! between two, and whose last save falls into a run as well. The next save
//! outside a run ends that.
use super::{DiskInstall, folder::Look};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    io,
    path::Path,
    sync::{Mutex, MutexGuard, PoisonError},
};

const RUNS: u32 = 2;
const QUIET_MS: u64 = 30_000;
const QUIETER: u64 = 2;
/// How long after the last look at the folders an open run needs another.
const LOOK_MS: u64 = 1_000;

#[derive(Default)]
struct Watched {
    /// [`Look::files`] after the last run, or later if no run is open.
    files: String,
    open: u32,
    began: u64,
    ended: u64,
    /// Changed in each run since they are here, and never between two.
    written: BTreeMap<String, Written>,
    own: BTreeSet<String>,
}

/// The runs that count, the quiet before them, and how long they took.
#[derive(Default)]
struct Written {
    runs: u32,
    quiet: u64,
    ran: u64,
}

static WATCHED: Mutex<BTreeMap<String, Watched>> = Mutex::new(BTreeMap::new());

fn watched() -> MutexGuard<'static, BTreeMap<String, Watched>> {
    WATCHED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn changed(before: &str, now: &str) -> BTreeSet<String> {
    if before == now {
        return BTreeSet::new();
    }
    let (before, now): (HashSet<_>, HashSet<_>) = (before.lines().collect(), now.lines().collect());
    let lines = before.symmetric_difference(&now);
    let files = lines.filter_map(|line| line.split('\0').next());
    files.map(str::to_owned).collect()
}

fn own(folder: &str) -> BTreeSet<String> {
    let all = watched();
    all.get(folder).map(|w| w.own.clone()).unwrap_or_default()
}

/// While no run is open, somebody else changes a file: it is an input. True
/// if it was the runs' own until now, so that `look` left it out.
fn looked(folder: &str, look: &Look) -> bool {
    let mut all = watched();
    let Some(w) = all.get_mut(folder).filter(|w| w.open == 0) else {
        return false;
    };
    let own = w.own.len();
    w.between(look);
    w.own.len() != own
}

/// A look for the keys, by which the change of such a file is seen.
pub(super) fn read(disk: &DiskInstall, folder: &str) -> io::Result<Look> {
    loop {
        let look = disk.look(folder, Some(&own(folder)))?;
        if !looked(folder, &look) {
            return Ok(look);
        }
    }
}

fn look(folder: &str) -> io::Result<Look> {
    DiskInstall::new(Path::new("/"))?.look(folder, Some(&own(folder)))
}

fn seen(folder: &str) -> io::Result<Look> {
    read(&DiskInstall::new(Path::new("/"))?, folder)
}

/// The digest of a folder now.
pub(crate) fn held(folder: &str) -> io::Result<String> {
    Ok(seen(folder)?.digest)
}

pub(crate) fn is_watched(folder: &str) -> bool {
    watched().contains_key(folder)
}

/// It moved during a run that ends now.
pub(crate) fn watch(folder: &str, now: u64) {
    let Ok(Look { files, .. }) = look(folder) else {
        return; // the next such run
    };
    watched()
        .entry(folder.to_owned())
        .or_insert_with(|| Watched {
            files,
            ended: now,
            ..Watched::default()
        });
}

/// What the linked folders hold before a run.
#[derive(Default)]
pub(crate) struct Before {
    folders: BTreeMap<String, Look>,
    /// Those that held something else during the run, with the file that
    /// changed last.
    pub seen: BTreeMap<String, String>,
    looked: u64,
}

impl Before {
    pub fn new(now: u64) -> Self {
        Self {
            looked: now,
            ..Self::default()
        }
    }

    /// While the run is open, once a second.
    pub fn look_again(&mut self, now: u64) {
        if now < self.looked + LOOK_MS {
            return;
        }
        self.looked = now;
        for (folder, before) in &self.folders {
            if self.seen.contains_key(folder) {
                continue;
            }
            // A file that is written right now can fail one look.
            let look = seen(folder).or_else(|_| seen(folder)).unwrap_or_default();
            if look.digest != before.digest {
                self.seen.insert(folder.clone(), look.last);
            }
        }
    }

    /// Its digest. A folder that cannot be read counts as one that moves.
    pub fn look(&mut self, folder: &str) -> &str {
        let look = seen(folder).unwrap_or_default();
        &self.folders.entry(folder.to_owned()).or_insert(look).digest
    }

    /// After the run, the folders with a file that changed meanwhile. None if
    /// one holds something else now or a look saw that, or else the files:
    /// somebody took the save back, or the text that was written is the same.
    pub fn changed(self) -> Vec<(String, Option<BTreeSet<String>>)> {
        let mut found = vec![];
        for (folder, before) in self.folders {
            let now = seen(&folder).unwrap_or_default();
            let moved = before.digest.is_empty() || before.digest != now.digest;
            if moved || self.seen.contains_key(&folder) {
                found.push((folder, None));
                continue;
            }
            let mut files = changed(&before.files, &now.files);
            let own = own(&folder);
            files.retain(|file| !own.contains(file));
            if !files.is_empty() {
                found.push((folder, Some(files)));
            }
        }
        found
    }
}

/// Watched folders that an open run uses. If it is dropped, nothing is known
/// of what the run wrote, so that counts as somebody else's.
#[derive(Default)]
pub(crate) struct Open(Vec<String>);

impl Open {
    pub fn new(folders: Vec<String>, now: u64) -> Self {
        let mut all = watched();
        for folder in &folders {
            let w = all.entry(folder.clone()).or_default();
            if w.open == 0 {
                w.began = now;
            }
            w.open += 1;
        }
        Self(folders)
    }

    /// After the run. True if a file is the runs' own from now on.
    pub fn close(mut self, now: u64) -> bool {
        let mut learned = false;
        for folder in std::mem::take(&mut self.0) {
            let look = look(&folder);
            let mut all = watched();
            let w = all.get_mut(&folder).expect("an open run holds it");
            w.open -= 1;
            // After an error, the next look finds what changed.
            let (0, Ok(look)) = (w.open, look) else {
                continue;
            };
            let own = w.own.len();
            w.end(&look, now);
            learned |= w.own.len() != own;
            if w.written.is_empty() && w.own.is_empty() {
                all.remove(&folder);
            }
        }
        learned
    }
}

impl Drop for Open {
    fn drop(&mut self) {
        for folder in &self.0 {
            let mut all = watched();
            all.entry(folder.clone()).and_modify(|w| w.open -= 1);
        }
    }
}

impl Watched {
    fn between(&mut self, look: &Look) {
        let moved = changed(&self.files, &look.files);
        self.files.clone_from(&look.files);
        self.written.retain(|file, _| !moved.contains(file));
        self.own.retain(|file| !moved.contains(file));
    }

    /// The last open run ended.
    fn end(&mut self, look: &Look, now: u64) {
        let moved = changed(&self.files, &look.files);
        let quiet = self.began.saturating_sub(self.ended);
        let ran = now.saturating_sub(self.began);
        self.files.clone_from(&look.files);
        self.ended = now;
        self.written.retain(|file, _| moved.contains(file));
        let mut learned = vec![];
        for file in moved.difference(&self.own) {
            // The first change can be somebody's. It only starts the row.
            let Some(written) = self.written.get_mut(file) else {
                self.written.insert(file.clone(), Written::default());
                continue;
            };
            if quiet >= QUIET_MS {
                written.runs += 1;
                written.quiet += quiet;
                written.ran += ran;
            }
            if written.runs >= RUNS && written.quiet >= QUIETER * written.ran {
                self.written.remove(file);
                learned.push(file.clone());
            }
        }
        self.own.extend(learned);
    }
}

#[cfg(test)]
#[path = "written_tests.rs"]
mod tests;
