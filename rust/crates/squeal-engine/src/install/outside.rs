//! 032-613: folders outside a worktree that its packages link to.
use std::collections::BTreeMap;

/// What one reader found, each folder by its real path.
#[derive(Clone, Debug, Default)]
pub(crate) struct Folders {
    /// The digest and the file that changed last, by its path in the folder.
    pub read: BTreeMap<String, (String, String)>,
    /// Links to a folder that holds the worktree or the user's files, by
    /// their target. Nothing is read there.
    pub refused: BTreeMap<String, String>,
}

impl Folders {
    /// What changed since `before`, with the file that did.
    pub fn moved<'a>(&'a self, before: &'a Self) -> impl Iterator<Item = (String, String)> + 'a {
        self.read.iter().filter_map(|(name, (digest, newest))| {
            let same = before.read.get(name).is_some_and(|(was, _)| was == digest);
            (!same).then(|| (name.clone(), newest.clone()))
        })
    }
}
