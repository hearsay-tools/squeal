//! The import lists of the last inventory (032-552). 2,500 tests with 570
//! imports each were 1.4 million strings for each worktree. The engine keeps
//! the lists as ids, so this shares them, and one name for each id.
use super::*;
use squeal_code_pass::crap::{Names, Walk};
use squeal_engine::{
    keying::{ClosureList, FileKey},
    revision::Ledger,
};
use std::collections::BTreeSet;

/// Ids are never recycled within a ledger, so equal lists name equal paths.
#[derive(Clone, PartialEq, Eq)]
pub(super) struct List {
    own: ClosureList,
    /// What the environment loads in the test's process, if `own` lacks it.
    before: Box<[usize]>,
}
impl List {
    fn new(own: ClosureList, before: Option<&ClosureList>) -> Self {
        let mut more: BTreeSet<_> = before.into_iter().flat_map(|l| l.slots()).collect();
        if !more.is_empty() {
            own.slots().for_each(|slot| {
                more.remove(&slot);
            });
        }
        Self {
            own,
            before: more.into_iter().collect(),
        }
    }
}
impl Walk for List {
    fn slots(&self) -> Box<dyn Iterator<Item = usize> + '_> {
        Box::new(self.own.slots().chain(self.before.iter().copied()))
    }
}
type Lists = HashMap<TestFileRef, (String, Arc<List>)>;

#[derive(Default)]
pub(super) struct Walks {
    lists: Lists,
    staged: Option<Lists>,
    names: Arc<Names>,
    /// Names resolved so far.
    pub named: usize,
}
impl Walks {
    /// Before the inventory's acknowledgement. True if a key or list moved.
    /// `before` has the environments that run in the process of each test.
    pub fn stage<'a>(
        &mut self,
        ledger: &Ledger,
        files: impl Iterator<Item = (TestFileRef, &'a FileKey)>,
        before: &HashMap<&str, ClosureList>,
    ) -> io::Result<bool> {
        for list in before.values() {
            self.name(ledger, list)?;
        }
        let mut lists = Lists::new();
        for (file, key) in files {
            // Take this copy, also of an equal list: the engine drops the last.
            let list = List::new(key.closure()?, before.get(file.project.as_str()));
            if self.lists.get(&file).is_none_or(|(_, old)| **old != list) {
                self.name(ledger, &list.own)?;
            }
            lists.insert(file, (key.key.clone(), Arc::new(list)));
        }
        let moved = lists != self.lists;
        self.staged = Some(lists);
        Ok(moved)
    }
    fn name(&mut self, ledger: &Ledger, list: &ClosureList) -> io::Result<()> {
        for (at, slot) in list.slots().enumerate() {
            if self.names.get(slot).is_none() {
                let name = list.name(ledger, at)?;
                // It copies only while a pass still reads the last names.
                Arc::make_mut(&mut self.names).set(slot, &name);
                self.named += 1;
            }
        }
        Ok(())
    }
    pub fn acknowledge(&mut self) {
        if let Some(lists) = self.staged.take() {
            self.lists = lists;
        }
    }
    pub fn names(&self) -> Arc<Names> {
        self.names.clone()
    }
    /// The list that made this key.
    pub fn of(&self, file: &TestFileRef, key: &str) -> Option<Arc<List>> {
        let (made, list) = self.lists.get(file)?;
        (made == key).then(|| list.clone())
    }
    pub fn paths(&self, file: &TestFileRef, key: &str) -> Option<impl Iterator<Item = &str>> {
        let (made, list) = self.lists.get(file)?;
        let names = list.own.slots().filter_map(|slot| self.names.get(slot));
        (made == key).then_some(names)
    }
}

#[cfg(test)]
#[path = "../../../tests/registration/walks.rs"]
mod tests;
