//! A look at the disk that a writer disturbed (032-573).
use super::*;

/// So many looks in a row may fail before the engine starts everything again.
/// With the pauses this is about 4.5 s.
const LOOKS: u32 = 8;
const PAUSE_MS: u64 = 50;
const LONGEST_MS: u64 = 1000;

/// The last looks. The default is one that succeeded.
#[derive(Default)]
pub(super) struct Looks {
    disturbed: u32,
    /// No look before this moment.
    pub again: u64,
    /// How many of them were the look that judges a run. A full look that
    /// succeeds comes before each, so it must not end this count.
    pub last: u32,
}

impl WorktreeEngine {
    /// Keeps count of each look, and says with the pause that it may be repeated.
    pub(super) fn looked<T>(&mut self, look: io::Result<T>) -> io::Result<T> {
        match &look {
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
