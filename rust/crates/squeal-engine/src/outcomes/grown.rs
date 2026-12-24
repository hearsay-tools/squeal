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

/// What a newer key names more than the selected one.
pub(super) struct Added {
    pub files: Vec<PathId>,
    folders: Vec<Option<PathId>>,
}

/// None if more than that differs. The key itself does not name an absent
/// file, only the inputs do.
pub(super) fn added(selected: &Selection, now: &Current) -> Option<Added> {
    if selected.frame.is_none() || selected.frame != now.frame {
        return None;
    }
    let folders = selected.listings.added(&now.listings)?;
    let old: HashSet<_> = selected.inputs.iter().collect();
    let more = now.inputs.iter().filter(|id| !old.contains(id));
    let files: Vec<_> = more.copied().collect();
    // Sets, so nothing is missing if the numbers match.
    let all = old.len() + files.len() == now.inputs.len();
    (all && !(files.is_empty() && folders.is_empty())).then_some(Added { files, folders })
}

/// Did all of it stand like this from before the launch until now? The ledger
/// can say so of a file it knew by then. It never knew a name that nobody had
/// asked for: of an absent one, only the directory without it can say so. So
/// can a folder of its own names.
pub(super) fn unchanged(added: &Added, ledger: &Ledger, flight: &Flight) -> bool {
    let known = |id: &&PathId| ledger.moved_at(**id).is_some_and(|at| at <= flight.epoch);
    let new: Vec<_> = added.files.iter().filter(|id| !known(id)).collect();
    if new.is_empty() && added.folders.is_empty() {
        return true;
    }
    if new.iter().any(|&&id| ledger.hash(id) != Content::Absent) {
        return false;
    }
    let name = |id| ledger.paths().require(id);
    let absent = new.iter().map(|&&id| name(id)).collect::<Result<_, _>>();
    let folders = added
        .folders
        .iter()
        .map(|dir| dir.map_or(Ok(&b""[..]), name));
    let (Ok(absent), Ok(folders)) = (absent, folders.collect::<Result<_, _>>()) else {
        return false;
    };
    let still = flight.still.as_ref();
    still.is_some_and(|still| still.holds(absent, folders).unwrap_or(false))
}

impl Selection {
    /// Judge the run as if it had been selected with the newer key.
    pub(super) fn grow(&mut self, now: &Current) {
        self.key.clone_from(&now.key);
        self.inputs.clone_from(&now.inputs);
        self.listings.grow(&now.listings);
    }
}
