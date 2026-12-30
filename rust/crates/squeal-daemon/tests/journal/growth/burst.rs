//! 032-1167: a second revision before discovery has not yet got fresh keys.
use super::*;

fn save(tree: &mut Tree<'_>, i: usize, text: &str) {
    fs::write(tree.root.join(format!("{i}.test.mjs")), text).unwrap();
    tree.j.engine_mut().reconcile();
    drive(
        &mut tree.j,
        |j| matches!(j.engine().pending(), Some((_, Write::Revision(s))) if s.number().is_some()),
    );
    commit(&mut tree.j);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn three_saves_before_relisting_keep_the_other_keys() {
    let repo = repo();
    let mut tree = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("burst"),
    };
    tree.current();
    for i in 1..=3 {
        save(&mut tree, i, &PASS.replace("works", "edited"));
        assert_eq!(tree.without_key().len(), i, "save {i}");
    }
    tree.current();
    tree.proven();
    tree.j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_changed_import_in_the_first_save_bars_the_next_subset() {
    let repo = repo();
    let mut tree = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("burst"),
    };
    tree.current();
    save(&mut tree, 1, &format!("import './m1.cjs'; {PASS}"));
    assert_eq!(tree.without_key().len(), 1);
    save(&mut tree, 2, &PASS.replace("works", "edited"));
    assert_eq!(tree.without_key().len(), FILES);
    tree.j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn repeated_saves_of_one_dirty_file_need_no_git_blob_of_the_dirty_bytes() {
    let repo = repo();
    let mut tree = Tree {
        repo: &repo,
        root: &repo.root,
        j: repo.start("burst"),
    };
    tree.current();
    for i in 1..=4 {
        save(&mut tree, 1, &PASS.replace("works", &format!("edit {i}")));
        assert_eq!(tree.without_key(), ["1.test.mjs"], "save {i}");
    }
    tree.j.retire().unwrap();
}
