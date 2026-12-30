//! 032-1167: a second revision before discovery has not yet got fresh keys.
use super::*;

fn listed(repo: &Repo) -> Tree<'_> {
    let mut tree = Tree {
        repo,
        root: &repo.root,
        j: repo.start("burst"),
    };
    tree.current();
    tree
}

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
    let mut tree = listed(&repo);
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
    let mut tree = listed(&repo);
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
    let mut tree = listed(&repo);
    for i in 1..=4 {
        save(&mut tree, 1, &PASS.replace("works", &format!("edit {i}")));
        assert_eq!(tree.without_key(), ["1.test.mjs"], "save {i}");
    }
    tree.j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_checkout_config_listing_or_foreign_write_ends_the_burst() {
    for what in ["head", "index", "branch", "config", "new test", "writer"] {
        let repo = repo();
        let mut tree = listed(&repo);
        save(&mut tree, 1, &format!("{PASS}// one"));
        assert_eq!(tree.without_key().len(), 1);
        let root = &repo.root;
        match what {
            "head" => crate::common::git(
                root,
                &[
                    "-c",
                    "user.name=T",
                    "-c",
                    "user.email=t@example.org",
                    "commit",
                    "--allow-empty",
                    "-qm",
                    "next",
                ],
            ),
            "index" => crate::common::git(root, &["add", "1.test.mjs"]),
            "branch" => crate::common::git(root, &["switch", "-qc", "other"]),
            "config" => fs::write(root.join("tsconfig.json"), "{}").unwrap(),
            "new test" => fs::write(root.join("new.test.mjs"), PASS).unwrap(),
            _ => {
                repo.fault_db()
                    .execute("UPDATE known_states SET summary='changed'", [])
                    .unwrap();
            }
        }
        save(&mut tree, 2, &format!("{PASS}// two"));
        assert_eq!(tree.without_key().len(), FILES, "{what}");
        tree.j.retire().unwrap();
    }
}

fn keys(tree: &Tree<'_>) -> BTreeMap<String, String> {
    tree.repo.read(|tx| {
        let mut rows = tx.prepare(
            "SELECT path,key FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL",
        )?;
        rows.query_map([tree.id()], |r| Ok((r.get(0)?, r.get(1)?)))?
            .collect()
    })
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn every_retained_key_matches_a_fresh_store_even_if_the_owner_dies() {
    let mut rng = Random::seeded(1167);
    for n in 2..=5 {
        let warm = repo();
        let mut tree = listed(&warm);
        let mut edits = BTreeMap::new();
        for k in 0..n {
            let i = 1 + rng.below(3);
            let text = PASS.replace("works", &format!("edit {n}.{k}"));
            save(&mut tree, i, &text);
            edits.insert(i, text);
            let kept = keys(&tree);
            assert_eq!(kept.len(), FILES - edits.len());
            tree.proven();
            let cold = repo();
            for (file, bytes) in &edits {
                fs::write(cold.root.join(format!("{file}.test.mjs")), bytes).unwrap();
            }
            let fresh = listed(&cold);
            let expected = keys(&fresh);
            for (path, key) in kept {
                assert_eq!(key, expected[&path], "{n}:{k} {path}");
            }
            fresh.j.retire().unwrap();
        }
        let id = tree.id();
        drop(tree.j);
        squeal_daemon::journal::fence(&warm.writer, &id).unwrap();
        let mut j = warm.start("again");
        ready(&mut j);
        for f in j.engine().status().files {
            if edits.keys().any(|i| f.file.path == format!("{i}.test.mjs")) {
                assert!(!f.current, "old pass on {}", f.file.path);
            }
        }
        j.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn only_the_whole_published_cache_can_stand_during_an_active_scan() {
    let repo = repo();
    let mut tree = super::first::listed(&repo);
    save(&mut tree, 1, &format!("{PASS}// one"));
    // Begin a first part and let it put the original whole list aside.
    drive(&mut tree.j, |j| !j.engine().can_confirm_refresh());
    tree.j.engine_mut().step(1, 1000).unwrap();
    assert!(!tree.j.engine().can_confirm_refresh());
    save(&mut tree, 2, &format!("{PASS}// two"));
    assert_eq!(tree.without_key().len(), 2);
    // The edit interrupted that scan. The next one has only the first
    // part's work, not the original whole list. It must not lend it.
    drive(&mut tree.j, |j| !j.engine().can_confirm_refresh());
    tree.j.engine_mut().step(1, 1000).unwrap();
    save(&mut tree, 3, &format!("{PASS}// three"));
    assert_eq!(tree.without_key().len(), FILES);
    tree.j.retire().unwrap();
}
