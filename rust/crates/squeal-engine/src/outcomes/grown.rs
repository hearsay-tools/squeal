//! 032-566. A run can read more than its key named, most often its first run
//! in a fresh clone. The key that names those reads too is as good as the
//! selected one, if each of them stood unchanged since before the run. See
//! "A run that read more" in NOTES.md.
use super::{Current, Flight, Ledger, PathId, Selection};
use crate::revision::Content;
use std::collections::HashSet;

/// What a key says beside the files and folders it names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Frame {
    pub environment: String,
    pub dependencies: String,
    pub runtime: String,
}

/// The inputs `now` has more than the selected key, if that is all the two
/// differ in. The key itself does not name an absent file, only the inputs do.
pub(super) fn added(selected: &Selection, now: &Current) -> Option<Vec<PathId>> {
    if selected.frame.is_none()
        || selected.frame != now.frame
        || !selected.listings.same_reads(&now.listings)
    {
        return None;
    }
    let old: HashSet<_> = selected.inputs.iter().collect();
    let more: Vec<_> = now
        .inputs
        .iter()
        .filter(|id| !old.contains(id))
        .copied()
        .collect();
    // Sets, so nothing is missing if the numbers match.
    (!more.is_empty() && old.len() + more.len() == now.inputs.len()).then_some(more)
}

/// Did each added input stand like this from before the launch until now? The
/// ledger can say so of what it knew by then. It never knew a name that nobody
/// had asked for: of an absent one, only the directory without it can say so.
pub(super) fn unchanged(added: &[PathId], ledger: &Ledger, flight: &Flight) -> bool {
    let known = |id: &&PathId| ledger.moved_at(**id).is_some_and(|at| at <= flight.epoch);
    let new: Vec<_> = added.iter().filter(|id| !known(id)).collect();
    if new.is_empty() {
        return true;
    }
    if new.iter().any(|&&id| ledger.hash(id) != Content::Absent) {
        return false;
    }
    let names = new.iter().map(|&&id| ledger.paths().require(id));
    let Ok(names) = names.collect::<Result<Vec<_>, _>>() else {
        return false;
    };
    let still = flight.still.as_ref();
    still.is_some_and(|still| still.absent(&names).unwrap_or(false))
}

impl Selection {
    /// Judge the run as if it had been selected with the newer key.
    pub(super) fn grow(&mut self, now: &Current) {
        self.key.clone_from(&now.key);
        self.inputs.clone_from(&now.inputs);
    }
}
