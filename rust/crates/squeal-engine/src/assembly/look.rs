//! A look at the disk that a writer disturbed (032-573).
use super::*;

/// So many looks in a row may fail before the engine starts everything again.
/// With the pauses this is about 4.5 s.
const LOOKS: u32 = 8;
/// After so many, a folder that moves disturbs no look any more (032-762).
/// Only the tests that list it wait. A file that is written while it is read
/// still does: no key can hold it.
const FOLDERS: u32 = 3;
const PAUSE_MS: u64 = 50;
const LONGEST_MS: u64 = 1000;

/// The last looks. The default is one that succeeded.
#[derive(Default)]
pub(super) struct Looks {
    disturbed: u32,
    /// Recent successful full disk passes, not narrow hints or cut-off calls.
    full: [Duration; 3],
    /// No look before this moment.
    pub again: u64,
    /// No hint is taken before this moment: the last look did without a folder
    /// that moves, and the hints of that one do not end.
    pub calm: u64,
    /// How many of them were the look that judges a run. A full look that
    /// succeeds comes before each, so it must not end this count.
    pub last: u32,
}

impl Looks {
    pub(super) fn completed(&mut self, took: Duration) {
        self.full.rotate_right(1);
        self.full[0] = took;
    }

    /// Give a short caller a chance until even the quickest recent look here
    /// would run out of time. A new engine starts with zeroes (032-1100).
    pub(super) fn fits(&self, left: Duration) -> bool {
        self.full.iter().any(|&took| took < left)
    }
}

impl WorktreeEngine {
    /// Keeps count of each look, and says with the pause that it may be repeated.
    pub(super) fn looked<T>(&mut self, look: io::Result<T>) -> io::Result<T> {
        match &look {
            // The next look is a strict one again, and if that one is disturbed
            // too it does not take three to do without.
            Ok(_) if self.looks.disturbed >= FOLDERS => {
                (self.looks.disturbed, self.looks.again) = (FOLDERS - 1, 0);
                self.looks.calm = self.now.saturating_add(LONGEST_MS);
            }
            // A reader that compares meanwhile makes the calm no longer.
            Ok(_) if self.folders_move() => (),
            Ok(_) => (self.looks.disturbed, self.looks.again) = (0, 0),
            Err(e) if e.kind() == io::ErrorKind::WouldBlock && self.looks.disturbed < LOOKS => {
                let pause = (PAUSE_MS << self.looks.disturbed).min(LONGEST_MS);
                self.looks.disturbed += 1;
                self.looks.again = self.now.saturating_add(pause);
            }
            Err(_) => self.looks.again = 0,
        }
        look
    }
    /// Asked before each look.
    pub(super) fn folders_move(&self) -> bool {
        self.looks.disturbed >= FOLDERS || self.now < self.looks.calm
    }
    /// A test that writes a file while the engine reads it says nothing about
    /// the runs and the runners, so nothing is dropped for it. The look failed
    /// before it changed anything: repeat it after the pause.
    pub(super) fn looks_again(&self, e: &io::Error) -> bool {
        e.kind() == io::ErrorKind::WouldBlock && self.now < self.looks.again
    }
    /// The same for the look that judges a run (032-579). The run still waits.
    pub(super) fn last_look_failed(&mut self, e: io::Error) -> io::Result<()> {
        self.looks.disturbed = std::mem::take(&mut self.looks.last);
        match self.looked(Err(e)) {
            Err(e) if self.looks_again(&e) => {
                self.looks.last = self.looks.disturbed;
                Ok(())
            }
            failed => failed,
        }
    }
}
