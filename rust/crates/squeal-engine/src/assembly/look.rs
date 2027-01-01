//! A look at the disk that a writer disturbed (032-573), or that git did not
//! answer (032-1321).
use super::*;
use squeal_wire::tree::NoAnswer;
use std::time::Instant;

/// So many looks in a row may fail before the engine starts everything again.
/// With the pauses this is about 4.5 s.
const LOOKS: u32 = 8;
/// After so many, a folder that moves disturbs no look any more (032-762).
/// Only the tests that list it wait. A file that is written while it is read
/// still does: no key can hold it.
const FOLDERS: u32 = 3;
const PAUSE_MS: u64 = 50;
const LONGEST_MS: u64 = 1000;
/// The same for git, whose trouble is most often the load of the computer. It
/// gets longer pauses, and never a shorter one than the call that failed took:
/// about 30 s, or 100 s if each call takes its whole time.
const CALLS: u32 = 8;
/// With no run in flight there is little to lose, and who waits for an answer is
/// to hear git's reason soon (032-1248).
const IDLE_CALLS: u32 = 2;
const CALL_PAUSE_MS: u64 = 250;
const CALL_LONGEST_MS: u64 = 8000;

/// The last looks. The default is one that succeeded.
#[derive(Default)]
pub(super) struct Looks {
    disturbed: u32,
    /// So many ended without an answer of git, in a row.
    unanswered: u32,
    /// The same of the steps that make keys. A look that succeeds is between two.
    unkeyed: u32,
    /// How long the last one took.
    pub took: Duration,
    /// One succeeded. Before that there is nothing to lose, and who starts the
    /// engine is told at once.
    began: bool,
    /// No look before this moment.
    pub again: u64,
    /// No hint is taken before this moment: the last look did without a folder
    /// that moves, and the hints of that one do not end.
    pub calm: u64,
    /// How many of them were the look that judges a run, `disturbed` and
    /// `unanswered`. A full look that succeeds comes before each, so it must
    /// not end this count.
    pub last: (u32, u32),
}

impl Looks {
    /// The last one failed because somebody wrote, and it is due again.
    pub fn disturbed(&self) -> bool {
        self.disturbed > 0 && self.again > 0
    }
}

impl WorktreeEngine {
    /// Keeps count of each look, and says with the pause that it may be repeated.
    pub(super) fn looked<T>(&mut self, look: io::Result<T>) -> io::Result<T> {
        if let Err(e) = &look
            && self.overdue(e)
        {
            return look;
        }
        if look.is_ok() {
            (self.looks.unanswered, self.looks.began) = (0, true);
        }
        if let Err(e) = &look {
            super::trace(|| format!("look fails, {} before it: {e}", self.looks.disturbed));
        }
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
            Err(e) if unheard(e) && self.looks.began && self.looks.unanswered < self.calls() => {
                let count = self.looks.unanswered;
                self.looks.unanswered += 1;
                self.git_rests(count);
            }
            Err(_) => self.looks.again = 0,
        }
        look
    }
    /// So many calls in a row may stay without an answer.
    fn calls(&self) -> u32 {
        if self.flights.is_empty() {
            IDLE_CALLS
        } else {
            CALLS
        }
    }
    /// The pause before git is asked again.
    fn git_rests(&mut self, count: u32) {
        let pause = (CALL_PAUSE_MS << count).min(CALL_LONGEST_MS);
        let looks = &mut self.looks;
        // `now` is from before the call.
        let took = looks.took.as_millis() as u64;
        looks.again = (self.now + took).saturating_add(pause.max(took));
    }
    /// The caller had no more time, which is no fault of git. The next look has.
    pub(super) fn overdue(&self, e: &io::Error) -> bool {
        e.kind() == io::ErrorKind::TimedOut && self.listing.overdue()
    }
    /// Asked before each look.
    pub(super) fn folders_move(&self) -> bool {
        self.looks.disturbed >= FOLDERS || self.now < self.looks.calm
    }
    /// A test that writes a file while the engine reads it says nothing about
    /// the runs and the runners, and neither does a git that fails, so nothing
    /// is dropped for it. The look failed before it changed anything: repeat it
    /// after the pause.
    pub(super) fn looks_again(&self, e: &io::Error) -> bool {
        (e.kind() == io::ErrorKind::WouldBlock || unheard(e)) && self.now < self.looks.again
    }
    /// The same for the look that judges a run (032-579). The run still waits.
    pub(super) fn last_look_failed(&mut self, e: io::Error) -> io::Result<()> {
        (self.looks.disturbed, self.looks.unanswered) = std::mem::take(&mut self.looks.last);
        match self.looked(Err(e)) {
            Err(e) if self.looks_again(&e) => {
                self.looks.last = (self.looks.disturbed, self.looks.unanswered);
                Ok(())
            }
            failed => failed,
        }
    }
    /// Once for each folder. It costs only the tests that read there their
    /// result, and nobody else would say why git shows nothing of it.
    pub(super) fn name_shut_folders(&mut self) {
        for dir in self.listing.shut() {
            if self.shut.insert(dir.clone()) {
                self.remarks.push(format!(
                    "Squeal may not open the folder {} (permission denied): it sees no file in it, \
                     and saves no result of a test that reads one",
                    String::from_utf8_lossy(dir)
                ));
            }
        }
    }
    /// Asked before keys are made: after a few tries without the folders that
    /// go away meanwhile.
    pub(super) fn keys_move(&self) -> bool {
        self.looks.unkeyed >= FOLDERS || self.folders_move()
    }
    /// Git is asked for the names of `inputs` too. Whether the keys are to be
    /// made again after the pause.
    pub(super) fn keys_again<T>(&mut self, keyed: &io::Result<T>, start: Instant) -> bool {
        let count = self.looks.unkeyed;
        let again = keyed.as_ref().is_err_and(NoAnswer::is) && count < self.calls();
        self.looks.unkeyed = if again { count + 1 } else { 0 };
        if again {
            self.looks.took = start.elapsed();
            self.git_rests(count);
        }
        again
    }
}

/// Git's trouble, not that of a folder that moved.
fn unheard(e: &io::Error) -> bool {
    NoAnswer::is(e) && e.kind() != io::ErrorKind::WouldBlock
}
