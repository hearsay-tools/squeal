//! A test rests after a few refused runs. What moved during its own run it can
//! have moved itself, and no event tells of a name that git ignores. So somebody
//! who writes in a folder that it lists is not seen, nor is the end of that. Its
//! folders are looked at while it rests: what moves then, somebody else moves.
use super::*;

/// The first look, and the pause after it. Each later one is twice as long.
const PROBE_MS: u64 = 250;
/// A test that lists more folders than this only rests.
const MOST: usize = 1_000;
/// What a run started and left behind can write after each run, and the end of
/// that would begin the next. So after so many rests in a row the folder has to
/// stand still for longer each time, up to this.
const RESTS: u32 = 5;
const RARE_MS: u64 = 600_000;

pub(super) struct Probe {
    at: u64,
    pause: u64,
    /// As the first look found it.
    first: Option<Read>,
}

impl Probe {
    fn new(now: u64) -> Self {
        Self {
            at: now + PROBE_MS,
            pause: PROBE_MS,
            first: None,
        }
    }
    pub fn at(&self) -> u64 {
        self.at
    }
}

impl Folder {
    pub(super) fn suspect(&mut self, now: u64) {
        self.probe = None;
        if !self.hidden {
            self.rests += 1;
            self.probe = Some(Probe::new(now));
        }
    }
    /// What such a look found. It hides the folder if somebody writes there.
    pub(super) fn probed(&mut self, read: Option<Read>, now: u64) {
        let Some(mut probe) = self.probe.take().filter(|_| !self.hidden) else {
            return;
        };
        if read.is_none() || probe.first.is_some() && read != probe.first {
            // The runs that it refused were moves too.
            self.moves = MOVES - 1;
            self.moved(now, u64::MAX, false);
            if let Some(more @ 1..) = self.rests.checked_sub(RESTS) {
                self.pause = (LONGEST_MS << more.min(5)).min(RARE_MS);
            }
            self.seen = read;
            self.found(now);
            return;
        }
        if probe.first.is_none() {
            (self.last, probe.first) = (now, read);
        } else {
            probe.pause *= 2;
        }
        probe.at = now + probe.pause;
        self.probe = Some(probe).filter(|p| p.pause <= LONGEST_MS);
    }
}

impl Listing {
    /// A test that lists these rests now.
    pub(crate) fn suspect(&mut self, dirs: Vec<Directory>, now: u64) {
        if dirs.len() > MOST {
            return;
        }
        for dir in dirs {
            let folder = self.restless.0.entry(dir);
            folder.or_insert_with(|| Folder::new(now)).suspect(now);
        }
    }

    /// Whether somebody writes in a folder of a test that rests. It is hidden
    /// then, which the next look has to tell. `runs`: one that is open can have
    /// moved it, and its end brings a look of its own.
    pub(crate) fn moves_alone(
        &mut self,
        ledger: &Ledger,
        now: u64,
        runs: bool,
    ) -> io::Result<bool> {
        let folders = self.restless.0.iter_mut();
        let mut due = vec![];
        for (&dir, folder) in folders.filter(|(_, f)| f.probe.is_some()) {
            if runs {
                folder.probe = Some(Probe::new(now));
            } else if folder.probe.as_ref().is_some_and(|p| now >= p.at) {
                due.push((dir, folder));
            }
        }
        if due.is_empty() {
            return Ok(false);
        }
        let root = Root::open(&self.repo.root)?;
        let mut hides = false;
        for (dir, folder) in due {
            folder.probed(now_read(&root, bare(ledger, dir)?)?, now);
            hides |= folder.hidden;
        }
        Ok(hides)
    }
}
