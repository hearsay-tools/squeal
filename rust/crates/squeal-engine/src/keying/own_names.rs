//! 032-784. Which names below a folder that a run made itself the next run asks
//! for again. One run cannot tell a fixed name from a random one, two can. See
//! "A name that is missing is an input" in the notes of the listing.
use super::{Id, Keying};
use crate::{
    listing::Own,
    revision::{Content, Ledger},
};
use squeal_json::Value;
use squeal_store::repos::TestFileRef;
use std::{
    collections::{HashMap, HashSet},
    hash::{DefaultHasher, Hash, Hasher},
    path::Path,
};

/// So many names are learned from one run alone, the shortest first. Once so
/// many are held that no run asks for again, the names of this test are random.
const FIRST: usize = 8;

/// Of each test file, the names of its last run that it did not learn.
pub(super) type Unproved = HashMap<Id, HashSet<u64>>;

fn strings<'a>(row: &'a Value, field: &str) -> impl Iterator<Item = &'a str> {
    let items = row.get(field).and_then(Value::as_array);
    items.into_iter().flatten().filter_map(Value::as_str)
}

fn hash(name: &str) -> u64 {
    let mut to = DefaultHasher::new();
    name.hash(&mut to);
    to.finish()
}

impl Keying {
    /// Clears `again` where nothing says that the next run asks for the name.
    /// `gone`: nothing has this name now. A folder that the run looked for is
    /// learned as a listing. That moves the key, so the run is refused, once.
    pub(crate) fn return_names(
        &mut self,
        ledger: &Ledger,
        file: &TestFileRef,
        row: &Value,
        own: &mut HashMap<String, Own>,
        gone: impl Fn(&str) -> bool,
    ) {
        let id = |name: &str| ledger.paths().lookup(name.as_bytes());
        let Some(test) = id(&file.path) else {
            return;
        };
        let test = (file.project.clone(), test);
        // Not in the store: after a restart it takes one run more.
        let last = self.unproved.remove(&test).unwrap_or_default();
        let made: HashSet<_> = strings(row, "written").collect();
        let listed: HashSet<_> = strings(row, "directories").collect();
        let held = self.observed.files.get(&test);
        let known = |name: &str| {
            let Some((held, id)) = held.zip(id(name)) else {
                return false;
            };
            match listed.contains(name) {
                true => held.directories.named().contains(&Some(id)),
                false => held.paths.contains(&id),
            }
        };
        let (mut folders, mut files): (Vec<_>, Vec<_>) = own
            .iter_mut()
            .filter(|(name, own)| own.again && !last.contains(&hash(name)) && !known(name))
            .partition(|(name, _)| listed.contains(&***name));
        // In a folder that stood a run asks for few names: all are learned.
        files.retain(|(name, own)| own.top != Path::new(name) || made.contains(&***name));
        if folders.is_empty() && files.is_empty() {
            return;
        }
        // What earlier runs of this test looked for, and this one did not.
        let held_folders = held.iter().flat_map(|h| h.directories.named());
        let mut other = held_folders.filter_map(|id| super::path(ledger, (*id)?).ok());
        let random_folders = other.any(|p| !listed.contains(p) && gone(p));
        let asked: HashSet<_> = strings(row, "paths").filter_map(id).collect();
        let held_files = held.iter().flat_map(|h| &h.paths);
        let other =
            held_files.filter(|p| !asked.contains(p) && ledger.hash(**p) == Content::Absent);
        let random_files = other.take(FIRST).count() == FIRST;
        let mut unproved = HashSet::new();
        for (new, random) in [(&mut folders, random_folders), (&mut files, random_files)] {
            new.sort_by_key(|(name, _)| (name.len(), *name));
            for (name, own) in new.iter_mut().skip(if random { 0 } else { FIRST }) {
                own.again = false;
                unproved.insert(hash(name));
            }
        }
        self.unproved.insert(test, unproved);
    }
}
