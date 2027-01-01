//! The import lists of the last inventory (032-552). 2,500 tests with 570
//! imports each were 1.4 million strings for each worktree. The engine keeps
//! the lists as ids, so this shares them, and one name for each id.
use super::*;
use squeal_code_pass::crap::{Names, Walk};
use squeal_engine::{
    assembly::Stands,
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
/// By slot of `Names`.
pub(super) struct Entries(Vec<bool>);
/// Longer lists of keys that stand.
type Grown = Vec<(TestFileRef, Arc<List>)>;

#[derive(Default)]
pub(super) struct Walks {
    lists: Arc<Lists>,
    staged: Option<Lists>,
    grown: Grown,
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
        let moved = lists != *self.lists;
        self.staged = Some(lists);
        Ok(moved)
    }
    /// Before the acknowledgement of keys that stand (032-1220).
    pub fn grow(&mut self, ledger: &Ledger, files: &[Stands]) -> io::Result<()> {
        self.grown.clear();
        for Stands { file, names } in files.iter().filter(|s| !s.names.is_empty()) {
            let old = self.lists.get(file);
            let (_, old) = old.ok_or_else(|| io::Error::other(format!("no list of {file:?}")))?;
            let own = old.own.with(ledger, names)?;
            let slots: HashSet<_> = own.slots().collect();
            let before = old.before.iter().copied();
            let before = before.filter(|slot| !slots.contains(slot)).collect();
            self.name(ledger, &own)?;
            self.grown
                .push((file.clone(), Arc::new(List { own, before })));
        }
        Ok(())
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
    /// The lists that `grow` made, now in force.
    pub fn acknowledge(&mut self) -> Grown {
        if let Some(lists) = self.staged.take() {
            self.lists = Arc::new(lists);
        }
        let grown = std::mem::take(&mut self.grown);
        if !grown.is_empty() {
            let lists = Arc::make_mut(&mut self.lists);
            for (file, new) in &grown {
                if let Some((_, list)) = lists.get_mut(file) {
                    *list = new.clone();
                }
            }
        }
        grown
    }
    pub fn names(&self) -> Arc<Names> {
        self.names.clone()
    }
    /// The list that made this key.
    pub fn of(&self, file: &TestFileRef, key: &str) -> Option<Arc<List>> {
        let (made, list) = self.lists.get(file)?;
        (made == key).then(|| list.clone())
    }
    /// The entries whose names `wanted` takes, for `reads`. A question about one
    /// source compares each name once, not once for each test that loads it:
    /// 2,000 tests with 1,300 imports each were 2.6 million texts (032-1264).
    pub fn entries(&self, wanted: impl FnMut(&str) -> bool) -> Entries {
        Entries(self.names.having(wanted))
    }
    /// Whether the list that made this key has one of them. `None`: no such list.
    pub fn reads(&self, file: &TestFileRef, key: &str, entries: &Entries) -> Option<bool> {
        let (made, list) = self.lists.get(file)?;
        let has = |slot: usize| entries.0.get(slot) == Some(&true);
        (made == key).then(|| list.own.slots().any(has))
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

/// The reader, not the owner, expands names on demand.
#[derive(Clone)]
pub(in crate::registration) struct ListsView(Arc<Lists>, Arc<Names>);
impl Walks {
    pub fn view(&self) -> ListsView {
        ListsView(self.lists.clone(), self.names())
    }
}
impl ListsView {
    /// The files with another list than in `old`, or with none there. A content
    /// edit can move a key while leaving its import list unchanged.
    pub fn moved(&self, old: &Self) -> HashSet<TestFileRef> {
        if Arc::ptr_eq(&self.0, &old.0) {
            return HashSet::new();
        }
        let other = |(f, (_, list)): &(&TestFileRef, &(String, Arc<List>))| {
            old.0.get(*f).is_none_or(|(_, old)| list.own != old.own)
        };
        let moved = self.0.iter().filter(other);
        moved.map(|(f, _)| f.clone()).collect()
    }
    pub fn key(&self, file: &TestFileRef) -> Option<&str> {
        self.0.get(file).map(|(key, _)| key.as_str())
    }
    /// Those of `files` with a wanted name in the list. It asks once for each name.
    pub fn having(
        &self,
        files: &mut dyn Iterator<Item = &TestFileRef>,
        wanted: impl FnMut(&str) -> bool,
    ) -> HashSet<TestFileRef> {
        let entries = self.1.having(wanted);
        let has = |slot: usize| entries.get(slot) == Some(&true);
        let list = |f: &TestFileRef| self.0.get(f).is_some_and(|(_, l)| l.own.slots().any(has));
        files.filter(|f| list(f)).cloned().collect()
    }

    pub fn paths(&self, file: &TestFileRef) -> Option<Vec<String>> {
        let (_, list) = self.0.get(file)?;
        list.own
            .slots()
            .map(|slot| self.1.get(slot).map(str::to_owned))
            .collect()
    }
}
