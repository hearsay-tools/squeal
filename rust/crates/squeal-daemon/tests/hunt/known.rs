//! Row 032-1208, which waits until after stable: a new or a gone `vx.mjs`
//! beside `vx.js` in an ignored folder. The next listing gives the test that
//! imports `vx` the key back that it had for the folder before, until a daemon
//! has started again and made its first inventory. Repaired? Then take out this file and what names it.
use super::{Hunt, world};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

/// The step that meets the row. It is left out unless `HUNT_SHADOW=1` or
/// `HUNT_ONLY` asks for it.
pub const SHADOW: &str = "shadow";
/// The one test that the row hits.
const FILE: &str = "name.test.mjs";

#[derive(Default)]
pub struct Known {
    /// Worktrees where the step came since the first inventory of their daemon.
    pub shadowed: BTreeSet<usize>,
    /// Those whose daemon started since. It begins with the keys of the last one.
    pub restarted: BTreeSet<usize>,
    /// Keys of the folder before, under which a run saved what the folder of
    /// its own time gave. Such a result stays in the store and is wrong later.
    mixed: BTreeMap<String, bool>,
}

/// The step: a name that an import takes before the one it has now.
pub fn toggle(root: &Path) -> &'static str {
    let path = root.join(world::LISTED).join("vx.mjs");
    if path.exists() {
        fs::remove_file(path).unwrap();
        "removes"
    } else {
        fs::write(path, "export default 1;\n").unwrap();
        "adds"
    }
}

impl Hunt {
    /// Whether an old key or a wrong result is this row and nothing else. Its
    /// key has to be what a cold engine makes from this same disk, but with
    /// the folder as it was before the step.
    pub fn is_row_1208(&mut self, at: usize, file: &str, key: &str, old: bool, pass: bool) -> bool {
        if file != FILE {
            return false;
        }
        if !old {
            return self.known.mixed.get(key) == Some(&pass);
        }
        if !self.known.shadowed.contains(&at) {
            return false;
        }
        let before = tempfile::tempdir().unwrap();
        super::copy(&self.root(at), before.path());
        toggle(before.path());
        let observed = self.observed();
        if self
            .make(before.path(), &observed)
            .get(FILE)
            .map(String::as_str)
            != Some(key)
        {
            return false;
        }
        if world::truth(before.path()).get(FILE) != Some(&pass) {
            // Only a run of today can have said it.
            if world::truth(&self.root(at)).get(FILE) != Some(&pass) {
                return false;
            }
            self.known.mixed.insert(key.into(), pass);
        }
        true
    }
}
