//! 032-1110: a first inventory with no proof from the preceding transaction.
use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn the_first_inventory_after_a_full_withdrawal_checks_only_the_key_it_brings() {
    let repo = repo();
    let mut reg = repo.registration(&repo.root, "own");
    reg.whole_listing = 2;
    reg.long_listing = 0;
    let mut tree = Tree {
        repo: &repo,
        root: &repo.root,
        j: Journal::start(&repo.scratch, &repo.writer, reg, 0, 100).unwrap(),
    };
    tree.current();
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
    assert_eq!(tree.without_key().len(), FILES - 1);
    assert_eq!(
        classified(&id) - before,
        1,
        "files checked after withdrawal"
    );
    tree.proven();
    tree.j.retire().unwrap();
}
