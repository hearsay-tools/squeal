//! 032-1186: a seed is not an edit. `impact` checks actual edits and
//! moved listings. Check the seed against the published readers as well.
use super::*;

#[test]
fn a_first_file_must_not_reach_a_published_input() {
    let mut ledger = Ledger::default();
    let mut index = Index::new(Weak::new(), 0, vec![]);
    let file = ledger.intern(b"sub/data").unwrap();
    let dir = ledger.intern(b"sub").unwrap();
    let setup = ledger.intern(b"setup.js").unwrap();
    let module = ledger.intern(b"m.js").unwrap();
    index.shared.insert(setup);
    index.readers.insert(module, vec![0]);
    assert!(!index.unclaimed(&ledger, setup));
    assert!(!index.unclaimed(&ledger, module));
    assert!(index.unclaimed(&ledger, file));
    index.directories.insert(Some(dir), vec![0]);
    assert!(!index.unclaimed(&ledger, file));
    assert!(!index.unclaimed(&ledger, dir));
    let other = ledger.intern(b"root").unwrap();
    assert!(index.unclaimed(&ledger, other));
    index.tops.push(1);
    assert!(!index.unclaimed(&ledger, other));
}

impl Index {
    pub(crate) fn unclaimed(&self, ledger: &Ledger, id: PathId) -> bool {
        let Ok(name) = path(ledger, id) else {
            return false;
        };
        let listed = match name.rsplit_once('/') {
            None => !self.tops.is_empty() || self.directories.contains_key(&None),
            Some((dir, _)) => ledger
                .paths()
                .lookup(dir.as_bytes())
                .is_some_and(|p| self.directories.contains_key(&Some(p))),
        };
        !listed
            && !self.shared.contains(&id)
            && !self.starts_with(id)
            && !self.readers.contains_key(&id)
            && !self.directories.contains_key(&Some(id))
            && !self.projects.values().any(|key| {
                key.patch_unbounded
                    || !key.patch_inodes.is_empty()
                    || !key.patch_subtrees.is_empty()
                    || !key.patch_components.is_empty()
            })
            && !self.declared.iter().any(|rule| rule.matches(name))
    }
}
