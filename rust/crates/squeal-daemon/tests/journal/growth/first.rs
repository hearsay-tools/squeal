//! First parts in the journal: classification (032-1110) and membership (032-1165).
use super::*;

fn listed(repo: &Repo) -> Tree<'_> {
    let mut reg = repo.registration(&repo.root, "own");
    reg.whole_listing = 5;
    reg.long_listing = 0;
    let mut tree = Tree {
        repo,
        root: &repo.root,
        j: Journal::start(&repo.scratch, &repo.writer, reg, 0, 100).unwrap(),
    };
    tree.current();
    tree
}

/// Even an inventory that marks the revision pending leaves all names in place.
fn check_membership(tree: &Tree<'_>, listed: bool) {
    check_rows(tree, FILES, listed);
}

fn check_rows(tree: &Tree<'_>, rows: usize, listed: bool) {
    let (count, refined): (i64, i64) = tree.repo.read(|tx| {
        tx.query_row(
            "SELECT count(*), (SELECT CAST(value AS INTEGER) FROM meta WHERE key='refined.'||?1)
             FROM test_file_keys WHERE worktree_id=?1",
            [tree.id()],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    });
    assert_eq!(count, rows as i64);
    assert_eq!(refined == tree.j.engine().ledger().number(), listed);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn the_first_inventory_after_a_full_withdrawal_checks_only_the_key_it_brings() {
    let repo = repo();
    let mut tree = listed(&repo);
    // Another writer invalidates the proof. The revision must take all keys.
    let db = repo.fault_db();
    db.execute("UPDATE known_states SET summary='changed'", [])
        .unwrap();
    assert_eq!(tree.edit("x.test.mjs", &reads(1)).len(), FILES);
    drive(&mut tree.j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    assert!(tree.j.engine().partial_inventory());
    let id = tree.id();
    let before = classified(&id);
    commit(&mut tree.j);
    check_membership(&tree, false);
    assert_eq!(tree.without_key().len(), FILES - 1);
    assert_eq!(
        classified(&id) - before,
        1,
        "files checked after withdrawal"
    );
    tree.proven();
    tree.j.retire().unwrap();
}

/// The fifth save at the discovery fence makes the four-file first part
/// too small for the edit. The next publication must still list every test.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_fifth_save_cannot_publish_the_interrupted_first_part_as_the_whole_list() {
    let repo = repo();
    let mut tree = listed(&repo);
    let save = |i| {
        let file = repo.root.join(format!("{i}.test.mjs"));
        fs::write(file, format!("{PASS}\n// edited")).unwrap();
    };
    for i in 1..=4 {
        save(i);
    }
    assert!(!tree.j.engine_mut().confirm_inputs(1000).unwrap());
    commit(&mut tree.j);
    drive(&mut tree.j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Revision(_))))
    });
    save(5);
    commit(&mut tree.j);
    tree.j.engine_mut().reconcile();
    drive(&mut tree.j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    commit(&mut tree.j);
    check_membership(&tree, true);
    tree.current();
    tree.j.retire().unwrap();
}

impl Tree<'_> {
    /// The files that the next hook reads again, `None` for all of them. The
    /// call itself compares what it then has with a read of all.
    fn reread(&self) -> Option<Vec<String>> {
        let files = squeal_daemon::test_news::reread(&self.repo.scratch, &self.id()).unwrap();
        files.map(|files| files.into_iter().collect())
    }

    /// Up to the next listing, and it is a first part.
    fn first_part(&mut self, rows: usize) {
        drive(&mut self.j, |j| {
            matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
        });
        assert!(self.j.engine().partial_inventory());
        commit(&mut self.j);
        check_rows(self, rows, false);
        self.proven();
    }
}

/// What a hook reads again after the withdrawal, after the first part, and
/// after the whole list with its runs. `rows` are those after the last two.
fn reads_again(change: impl Fn(&Path), rows: [usize; 2]) -> [Option<Vec<String>>; 3] {
    let repo = repo();
    // `2.test.mjs` has its name and does not read it.
    let reader = format!("import './2.mjs';\n{PASS}");
    fs::write(repo.root.join("1.test.mjs"), reader).unwrap();
    fs::write(repo.root.join("2.mjs"), "export default 1;").unwrap();
    let mut tree = listed(&repo);
    assert_eq!(tree.reread(), None, "the first read");
    assert_eq!(tree.reread(), Some(vec![]));
    change(&repo.root);
    tree.j.sync_shared().unwrap();
    assert!(!tree.j.engine_mut().confirm_inputs(1000).unwrap());
    commit(&mut tree.j);
    let withdrawn = tree.reread();
    tree.first_part(rows[0]);
    let part = tree.reread();
    drive(&mut tree.j, |j| {
        let files = j.engine().status().files;
        j.engine().control().ready && files.len() == rows[1] && files.iter().all(|f| f.current)
    });
    check_rows(&tree, rows[1], true);
    let whole = tree.reread();
    tree.proven();
    tree.j.retire().unwrap();
    [withdrawn, part, whole]
}

fn some(files: &[&str]) -> Option<Vec<String>> {
    Some(files.iter().map(|f| f.to_string()).collect())
}

/// 032-1235: it told of the whole worktree, so each save of a large project
/// had every recorded result read again.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_hook_after_a_first_part_reads_the_edited_test_again_and_no_other() {
    let edit = |root: &Path| fs::write(root.join("x.test.mjs"), reads(1)).unwrap();
    let one = some(&["x.test.mjs"]);
    assert_eq!(
        reads_again(edit, [FILES; 2]),
        [one.clone(), one.clone(), one]
    );
}

/// Not of the test that only has the name of the edited file.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_hook_after_a_first_part_reads_the_tests_of_an_edited_source_again() {
    let edit = |root: &Path| fs::write(root.join("2.mjs"), "export default 2;").unwrap();
    let reader = some(&["1.test.mjs"]);
    assert_eq!(
        reads_again(edit, [FILES; 2]),
        [reader.clone(), reader.clone(), reader]
    );
}

/// The withdrawal was of all, so this first part names no files.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_first_part_after_a_new_test_is_read_as_the_store_has_it() {
    let new = |root: &Path| fs::write(root.join("new.test.mjs"), PASS).unwrap();
    let [withdrawn, part, whole] = reads_again(new, [FILES + 1; 2]);
    assert_eq!([withdrawn, part], [None, None]);
    // Each got its key back.
    assert_eq!(whole.map(|files| files.len()), Some(FILES + 1));
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_first_part_after_a_removed_test_is_read_as_the_store_has_it() {
    let gone = |root: &Path| {
        fs::remove_file(root.join("11.test.mjs")).unwrap();
        fs::write(root.join("x.test.mjs"), reads(1)).unwrap();
    };
    let [withdrawn, part, whole] = reads_again(gone, [FILES, FILES - 1]);
    assert_eq!([withdrawn, part], [None, None]);
    // With the one that is gone.
    assert_eq!(whole.map(|files| files.len()), Some(FILES));
}

/// Between a first part and the whole list, another save.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_save_between_a_first_part_and_the_whole_list_withdraws_its_own_tests() {
    let mut failed = false;
    for (second, again) in [
        ("x.test.mjs", reads(2)),
        ("3.test.mjs", format!("{PASS}\n// again")),
    ] {
        let repo = repo();
        let mut tree = listed(&repo);
        assert_eq!(tree.edit("x.test.mjs", &reads(1)), ["x.test.mjs"]);
        tree.first_part(FILES);
        fs::write(repo.root.join(second), &again).unwrap();
        tree.j.sync_shared().unwrap();
        let now = tree.j.engine_mut().confirm_inputs(1000).unwrap();
        drive(&mut tree.j, |j| {
            matches!(j.engine().pending(), Some((_, Write::Revision(_))))
        });
        let partial = tree.j.engine().partial_inventory();
        commit(&mut tree.j);
        let open = tree.without_key();
        println!(
            "BETWEEN {second} confirmed={now} partial={partial} withdrawn={} of {FILES}: {open:?}",
            open.len()
        );
        failed |= partial && open.len() > 2;
        tree.current();
        tree.proven();
        tree.j.retire().unwrap();
    }
    assert!(!failed);
}
