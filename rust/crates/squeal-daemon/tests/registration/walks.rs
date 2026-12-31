//! 032-552. An inventory resolves only the names that no earlier one did.
use super::*;
use crate::{
    journal::Journal,
    registration::faults::fixture::journal::{Repo, commit, drive},
};
use squeal_json::{array, object};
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
    let next = |j: &mut Journal, walks: &mut Walks| {
        j.engine_mut().reconcile();
        drive(j, |j| {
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
        commit(j);
        (moved, walks.named - named)
    };
    let (moved, named) = next(&mut j, &mut walks);
    assert!(moved && named > 1);
    assert_eq!(next(&mut j, &mut walks), (false, 0));
    fs::write(repo.root.join("repo.mjs"), "export default 2;").unwrap();
    assert_eq!(
        next(&mut j, &mut walks),
        (true, 0),
        "a new key, the same names"
    );
    let text = "import './later.mjs'; export default 2;";
    fs::write(repo.root.join("repo.mjs"), text).unwrap();
    assert_eq!(next(&mut j, &mut walks), (true, 1));

    // Another worktree tells of a name that is nowhere here, and the key stands.
    drive(&mut j, |j| {
        j.engine().pending().is_none() && j.engine().control().ready
    });
    let e = j.engine_mut();
    let file = e.inventory_files().next().unwrap();
    let key = e.status().files[0].key.clone();
    let told = object! {"observed" => array![object! {
        "testFile" => file.json(), "paths" => array!["none/file.mjs"], "directories" => array![]
    }]};
    let stands = e.take_news(
        &[(Some(&told), &[])],
        Some(std::slice::from_ref(&file)),
        false,
    );
    assert!(stands.unwrap());
    let Some((_, Write::Kept(_, files))) = e.pending() else {
        panic!("a listing")
    };
    let reads = |walks: &Walks| {
        let mut compared = 0;
        let entries = walks.entries(|name| {
            compared += 1;
            name == "none/file.mjs"
        });
        // Each name once, however many lists have it (032-1264).
        assert_eq!(compared, walks.named);
        assert_eq!(walks.reads(&file, "another key", &entries), None);
        walks.reads(&file, &key, &entries).unwrap()
    };
    let named = walks.named;
    walks.grow(e.ledger(), files).unwrap();
    assert!(!reads(&walks), "before the acknowledgement");
    assert_eq!(walks.acknowledge().len(), 1);
    assert!(reads(&walks) && walks.named == named + 1);
    commit(&mut j);
    // A listing then finds nothing else.
    assert_eq!(next(&mut j, &mut walks), (false, 0));
    j.retire().unwrap();
}
