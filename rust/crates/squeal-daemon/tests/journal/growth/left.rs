//! 032-1233: a whole listing writes the rows that it changes, and one that says
//! which revision it listed. Each reader gives the rows it left that revision.
use super::*;
use squeal_store::{StoreKind, repos};

/// The revision that each file's row has itself, and the one that readers see.
fn revisions(tree: &Tree<'_>) -> BTreeMap<String, (i64, i64)> {
    tree.repo.read(|tx| {
        let store = squeal_store::Snapshot::borrowed(tx, StoreKind::Main);
        let mut own = tx.prepare(
            "SELECT revision FROM test_file_keys WHERE worktree_id=? AND project=? AND path=?",
        )?;
        let rows = repos::test_file_keys(&store, &tree.id()).unwrap();
        rows.into_iter()
            .map(|k| {
                let f = k.test_file;
                let row = own.query_row([&tree.id(), &f.project, &f.path], |r| r.get(0))?;
                Ok((f.path, (row, k.revision)))
            })
            .collect()
    })
}

fn at(tree: &Tree<'_>, revision: i64) -> Vec<String> {
    let rows = revisions(tree).into_iter();
    rows.filter(|(_, (own, _))| *own == revision)
        .map(|(path, _)| path)
        .collect()
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_save_writes_the_row_of_the_file_that_it_moved_and_no_other() {
    let repo = repo();
    let mut tree = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("own"),
    };
    tree.current();
    let number = |tree: &Tree<'_>| tree.j.engine().ledger().number();
    let seen = |tree: &Tree<'_>| {
        let all = revisions(tree).into_values();
        let seen: std::collections::BTreeSet<_> = all.map(|(_, seen)| seen).collect();
        seen.into_iter().collect::<Vec<_>>()
    };
    assert_eq!(seen(&tree), [number(&tree)]);
    for n in 1..4 {
        assert_eq!(tree.edit("x.test.mjs", &reads(n)), ["x.test.mjs"]);
        // Its listing is still to come: no row has this revision.
        assert_eq!(seen(&tree), [number(&tree) - 1]);
        tree.current();
        assert_eq!(at(&tree, number(&tree)), ["x.test.mjs"], "save {n}");
        assert_eq!(seen(&tree), [number(&tree)]);
        tree.proven();
    }
    // A new test file withdraws all with one row, so only its own one is new.
    fs::write(repo.root.join("new.test.mjs"), PASS).unwrap();
    tree.j.engine_mut().reconcile();
    drive(&mut tree.j, |j| {
        let files = j.engine().status().files;
        j.engine().control().ready && files.len() == FILES + 1 && files.iter().all(|f| f.current)
    });
    assert_eq!(at(&tree, number(&tree)), ["new.test.mjs"]);
    assert_eq!(seen(&tree), [number(&tree)]);
    // The next owner lists all of it again and finds nothing to write.
    tree.j.retire().unwrap();
    tree.j = repo.start("next");
    drive(&mut tree.j, |j| {
        j.engine().control().ready && j.engine().status().files.iter().all(|f| f.current)
    });
    assert_eq!(seen(&tree), [number(&tree)]);
    tree.j.retire().unwrap();
}
