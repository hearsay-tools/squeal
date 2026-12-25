//! 032-635: one queue-only move of a source path's readers, at the observed
//! revision and keys: no run is asked and no group opened for a reader (spec
//! 032 D15). The first look can meet a daemon that is busy for that moment.
//! Asked only then, the readers stay in catch-up's quiet wait, longer than
//! most waits. So a busy daemon is asked again at the next look, and once it
//! took the question it is not asked again for the same edit. A new edit puts
//! its readers back into the queue: the wait asks for those.
use super::*;
use squeal_daemon::socket::Explicit;
use std::io;

#[derive(Default)]
pub(super) struct MoveUp {
    /// The revision the daemon took the question at.
    taken: Option<i64>,
    /// The last look's question met a busy daemon.
    busy: bool,
    /// Another refusal, told when it came: the next look would meet it too.
    refused: bool,
}

/// The daemon's own word that it did nothing yet, not a call without an answer.
fn busy(e: &io::Error) -> bool {
    e.kind() == io::ErrorKind::WouldBlock && e.raw_os_error().is_none()
}

impl MoveUp {
    /// Whether the daemon took a question now, so that the cut is old.
    pub fn ask(
        &mut self,
        live: &Live,
        store: &Store,
        selected: &Selection,
        end: Instant,
        io: &mut Io<'_>,
    ) -> bool {
        // A synced cut: every selected row carries the one revision.
        let revision = selected.files.first().map(|f| f.row.revision);
        if self.refused || self.taken == revision || Instant::now() >= end {
            return false;
        }
        let asked = promote::readers(store, selected)
            .map_err(io::Error::other)
            .and_then(|readers| {
                if readers.is_empty() || Instant::now() >= end {
                    return Ok(false);
                }
                let action = Explicit::MoveUp {
                    revision: readers.revision,
                    files: readers.promote,
                    release: readers.release,
                };
                live.explicit(action, end).map(|()| true)
            });
        self.busy = asked.as_ref().is_err_and(busy);
        match asked {
            Ok(true) => {
                self.taken = revision;
                true
            }
            Ok(false) => false,
            Err(e) => {
                if !self.busy {
                    self.refused = true;
                    tell(io, &e);
                }
                false
            }
        }
    }

    /// The wait ends: its last question may still be open.
    pub fn unheard(&self, io: &mut Io<'_>) {
        if self.busy {
            tell(io, &"the daemon was busy");
        }
    }
}

fn tell(io: &mut Io<'_>, why: &dyn std::fmt::Display) {
    let _ = writeln!(io.stderr, "squeal status: readers not moved up: {why}");
}
