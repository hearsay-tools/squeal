//! 032-552. An inventory resolves only the names that no earlier one did.
use super::*;
use crate::registration::faults::fixture::journal::{Repo, commit, drive};
use std::fs;

const TEST: &str = "import './repo.mjs'; import test from 'node:test'; test('works',()=>{});";

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_inventory_shares_its_lists_and_names_only_what_is_new() {
    let repo = Repo::live(TEST, true);
    fs::write(repo.root.join("later.mjs"), "export default 1;").unwrap();
    let mut j = repo.start("a");
    j.engine_mut().hold_until(Some(u64::MAX));
    let mut walks = Walks::default();
    let mut next = |walks: &mut Walks| {
        j.engine_mut().reconcile();
        drive(&mut j, |j| {
            matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
        });
        let named = walks.named;
        let e = j.engine();
        let Some((_, Write::Inventory(index))) = e.pending() else {
            unreachable!()
        };
        let mut files = Vec::new();
        let mut paths = Vec::new();
        for file in e.inventory_files() {
            let key = index.get(e.ledger(), &file).unwrap();
            paths.push((
                file.clone(),
                key.key.clone(),
                key.closure_paths(e.ledger()).unwrap(),
            ));
            files.push((file, key));
        }
        let moved = walks
            .stage(e.ledger(), files.into_iter(), &HashMap::new())
            .unwrap();
        walks.acknowledge();
        for (file, key, paths) in &paths {
            assert!(walks.paths(file, key).unwrap().eq(paths));
            assert!(walks.paths(file, "another key").is_none());
        }
        commit(&mut j);
        (moved, walks.named - named)
    };
    let (moved, named) = next(&mut walks);
    assert!(moved && named > 1);
    assert_eq!(next(&mut walks), (false, 0));
    fs::write(repo.root.join("repo.mjs"), "export default 2;").unwrap();
    assert_eq!(next(&mut walks), (true, 0), "a new key, the same names");
    let text = "import './later.mjs'; export default 2;";
    fs::write(repo.root.join("repo.mjs"), text).unwrap();
    assert_eq!(next(&mut walks), (true, 1));
    j.retire().unwrap();
}
