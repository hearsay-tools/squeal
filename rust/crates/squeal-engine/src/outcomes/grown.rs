//! 032-566. A run can read more than its key named, most often its first run
//! in a fresh clone. The key that names those reads too is as good as the
//! selected one, if each of them stood unchanged since before the run. See
//! "A run that read more" in NOTES.md.
use super::{Current, Flight, Ledger, PathId, Selection};
use crate::{listing::Names, revision::Content};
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

/// Did all of it stand like this from before the launch until now? Nobody
/// looked while the run was on, so only what the disk says of itself counts
/// (`Still`), also for a name the ledger knew as absent. Of the bytes of a
/// file it knew, the look before this one has compared times and inode.
pub(super) fn unchanged(added: &Added, ledger: &Ledger, flight: &Flight) -> bool {
    let Some(still) = &flight.still else {
        return false;
    };
    let mut names = Names::default();
    for &id in &added.files {
        let known = ledger.moved_at(id).is_some_and(|at| at <= flight.epoch);
        let Ok(name) = ledger.paths().require(id) else {
            return false;
        };
        match ledger.hash(id) {
            Content::Absent => names.absent.push(name),
            Content::Present(_) if known => names.files.push(name),
            _ => return false,
        }
    }
    for dir in &added.folders {
        let Ok(name) = dir.map_or(Ok(&b""[..]), |id| ledger.paths().require(id)) else {
            return false;
        };
        names.folders.push(name);
    }
    still.holds(names).unwrap_or(false)
}

impl Selection {
    /// Judge the run as if it had been selected with the newer key.
    pub(super) fn grow(&mut self, now: &Current) {
        self.key.clone_from(&now.key);
        self.inputs.clone_from(&now.inputs);
        self.listings.grow(&now.listings);
    }
}
