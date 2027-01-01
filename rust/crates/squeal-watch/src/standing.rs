//! 032-1326. Did each of these folders stay where it was, with the names it had,
//! between two moments? The system tells of each name that comes or goes while
//! the call that does it still runs. Who asks need not open the folders before.
use super::{Feed, Loss, native::Watch};
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// The folders below the root that are watched now, and each one above them.
pub struct Standing(HashSet<PathBuf>);

impl Standing {
    pub fn has(&self, folder: &Path) -> bool {
        self.0.contains(folder)
    }
}

/// Where a name came or went since somebody began to ask.
#[derive(Default)]
pub(super) struct Moved {
    folders: HashSet<PathBuf>,
    /// There may have been others.
    lost: bool,
}

impl Feed {
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub(super) fn moved_in(&mut self, folder: &Path) {
        if let Some(moved) = &mut self.moved
            && !moved.folders.contains(folder)
        {
            moved.folders.insert(folder.to_owned());
        }
    }

    pub(super) fn moved_unseen(&mut self, reason: &Loss) {
        if let Some(moved) = &mut self.moved {
            // Without room for more hints each event is still read here.
            moved.lost |= !matches!(reason, Loss::Capacity);
        }
    }
}

impl Watch {
    /// Begin to ask. None where an event does not tell of each change
    /// ([`Self::may_wait`]), or while more of them wait than are read at once.
    pub fn standing(&mut self) -> Option<Standing> {
        self.feed.moved = Some(Moved::default());
        // The new watches that a loss asks for come after the next batch.
        if self.pump() || self.feed.lost.is_some() || !self.told_all_moves() {
            self.feed.moved = None;
            return None;
        }
        let watched = self.native.as_ref().map_or(vec![], |n| n.standing());
        // A folder comes after the one that it is in.
        let mut folders = HashSet::with_capacity(watched.len());
        for path in watched {
            let above = path.parent().unwrap_or(Path::new(""));
            if above.as_os_str().is_empty() || folders.contains(above) {
                folders.insert(path.to_owned());
            }
        }
        self.feed.moved = Some(Moved::default());
        Some(Standing(folders))
    }

    /// The end of what [`Self::standing`] began: no name came or went in one of
    /// these folders or in the root since, and nothing was mounted there.
    pub fn stood(&mut self, folders: &HashSet<PathBuf>) -> bool {
        let more = self.pump();
        let told = !more && self.told_all_moves();
        let Some(moved) = self.feed.moved.take() else {
            return false;
        };
        let theirs = |p: &PathBuf| p.as_os_str().is_empty() || folders.contains(p);
        told && !moved.lost && !moved.folders.iter().any(theirs)
    }

    /// No event tells of a mount or of a root that somebody moved with all
    /// that is around it, so this looks.
    fn told_all_moves(&mut self) -> bool {
        if self.needs_rearm() || self.limit().is_some() {
            return false;
        }
        let Some(native) = &mut self.native else {
            return false;
        };
        if native.remounted() {
            self.feed.report_loss(Loss::Dropped);
            return false;
        }
        native.tells_all() && native.root.is_at(&self.root)
    }
}
