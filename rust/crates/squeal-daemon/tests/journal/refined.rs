//! Row 032-448: the native daemon owns `refined.<worktree>` (spec 001 D2). A stable
//! 0.1.812 store keeps the revision its TypeScript scheduler last refined; the native
//! inventory commit must advance it, or every reader holds the next revision unlisted.
use super::fixture::*;
use rusqlite::OptionalExtension;
use squeal_daemon::{journal::Journal, ledger};
use squeal_engine::assembly::Write;
use squeal_keys::files::worktree_id;
use std::fs;

fn marker(repo: &Repo, id: &str) -> Option<String> {
    repo.read(|tx| {
        tx.query_row(
            "SELECT value FROM meta WHERE key='refined.'||?",
            [id],
            |r| r.get(0),
        )
        .optional()
    })
}

fn revision(repo: &Repo, id: &str) -> i64 {
    repo.read(|tx| ledger::load(tx, id)).revision
}

/// A marker as stable's `recordRefinedApplied` leaves it, before any native start.
fn plant(repo: &Repo, root: &std::path::Path, value: &str) -> String {
    let id = worktree_id(root.to_str().unwrap());
    repo.fault_db()
        .execute(
            "INSERT INTO meta(key,value) VALUES ('refined.'||?1,?2)",
            [&id, value],
        )
        .unwrap();
    id
}

fn listed(j: &mut Journal, files: usize) {
    j.engine_mut().hold_until(Some(u64::MAX));
    drive(j, |j| {
        j.engine().control().ready && j.engine().status().files.len() == files
    });
}

/// The fixture has no watch: a written file reaches the engine through a reconcile.
fn write(j: &mut Journal, path: std::path::PathBuf, text: &str) {
    fs::write(path, text).unwrap();
    j.engine_mut().reconcile();
}

/// Stops with the revision committed and its inventory not yet captured.
fn revision_only(j: &mut Journal) {
    drive(j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Revision(_))))
    });
    assert!(commit(j).is_empty());
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn upgraded_marker_advances_with_the_inventory_that_lists_a_new_file() {
    let repo = Repo::live(PASS, false);
    let id = plant(&repo, &repo.root, "0");
    let mut j = repo.start("owner");
    listed(&mut j, 1);
    assert_eq!(marker(&repo, &id).as_deref(), Some("0"));
    write(
        &mut j,
        repo.root.join("x.test.mjs"),
        "import test from 'node:test'; test('works',()=>{ throw Error('broken'); });",
    );
    write(&mut j, repo.root.join("n.test.mjs"), PASS);
    revision_only(&mut j);
    let rev = revision(&repo, &id);
    assert!(rev >= 1);
    // Genuinely pending: the revision is durable, its listing is not.
    assert_eq!(marker(&repo, &id).as_deref(), Some("0"));
    listed(&mut j, 2);
    assert_eq!(marker(&repo, &id), Some(rev.to_string()));
    j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn fresh_store_records_each_published_revision() {
    let repo = Repo::live(PASS, false);
    let id = worktree_id(repo.root.to_str().unwrap());
    assert_eq!(marker(&repo, &id), None);
    let mut j = repo.start("owner");
    listed(&mut j, 1);
    assert_eq!(marker(&repo, &id), Some(revision(&repo, &id).to_string()));
    // A source-only edit, then a new test file: each numbered revision publishes.
    write(&mut j, repo.root.join("repo.mjs"), "export default 2;");
    revision_only(&mut j);
    let source = revision(&repo, &id);
    assert_eq!(marker(&repo, &id), Some((source - 1).to_string()));
    listed(&mut j, 1);
    assert_eq!(marker(&repo, &id), Some(source.to_string()));
    write(&mut j, repo.root.join("n.test.mjs"), PASS);
    revision_only(&mut j);
    let added = revision(&repo, &id);
    assert!(added > source);
    assert_eq!(marker(&repo, &id), Some(source.to_string()));
    listed(&mut j, 2);
    assert_eq!(marker(&repo, &id), Some(added.to_string()));
    j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_whole_marker_is_never_lowered_and_an_unreadable_one_is_replaced() {
    // Kept only as every reader reads it, a whole number at or above the revision:
    // `Number(" 1e2 ")` is 100 and `Number("")` is 0. `Infinity`, a fraction and `NaN`
    // read as no marker, so the checked revision replaces them.
    for (planted, kept) in [
        ("99", true),
        (" 1e2 ", true),
        ("", true),
        ("Infinity", false),
        ("99.5", false),
        ("x", false),
        ("-1", false),
    ] {
        let repo = Repo::live(PASS, false);
        let id = plant(&repo, &repo.root, planted);
        let mut j = repo.start("owner");
        listed(&mut j, 1);
        let expected = if kept {
            planted.to_owned()
        } else {
            revision(&repo, &id).to_string()
        };
        assert_eq!(marker(&repo, &id), Some(expected), "planted {planted:?}");
        j.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_rolled_back_inventory_leaves_its_revision_pending() {
    let repo = Repo::live(PASS, false);
    let id = plant(&repo, &repo.root, "0");
    let mut j = repo.start("owner");
    listed(&mut j, 1);
    write(&mut j, repo.root.join("n.test.mjs"), PASS);
    revision_only(&mut j);
    let rev = revision(&repo, &id);
    drive(&mut j, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    repo.rollback(&mut j);
    assert_eq!(marker(&repo, &id).as_deref(), Some("0"));
    assert!(j.engine().status().files.len() <= 2);
    listed(&mut j, 2);
    assert_eq!(marker(&repo, &id), Some(rev.to_string()));
    j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn restart_keeps_the_revision_pending_until_the_next_owner_lists_it() {
    let repo = Repo::live(PASS, false);
    let id = plant(&repo, &repo.root, "0");
    let mut j = repo.start("owner");
    listed(&mut j, 1);
    write(&mut j, repo.root.join("n.test.mjs"), PASS);
    revision_only(&mut j);
    let rev = revision(&repo, &id);
    j.retire().unwrap();
    assert_eq!(marker(&repo, &id).as_deref(), Some("0"));
    let mut next = repo.start("restarted");
    listed(&mut next, 2);
    assert!(revision(&repo, &id) >= rev);
    assert_eq!(marker(&repo, &id), Some(revision(&repo, &id).to_string()));
    next.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn siblings_keep_their_own_markers() {
    let repo = Repo::live(PASS, false);
    let peer_root = repo.linked();
    let own = plant(&repo, &repo.root, "0");
    let peer = worktree_id(peer_root.to_str().unwrap());
    let mut a = repo.start("owner");
    let mut b = repo.at(&peer_root, "sibling");
    listed(&mut a, 1);
    listed(&mut b, 1);
    assert_eq!(
        marker(&repo, &peer),
        Some(revision(&repo, &peer).to_string())
    );
    write(&mut b, peer_root.join("n.test.mjs"), PASS);
    listed(&mut b, 2);
    assert_eq!(
        marker(&repo, &peer),
        Some(revision(&repo, &peer).to_string())
    );
    // The owner's listing is untouched by the sibling's.
    assert_eq!(marker(&repo, &own), Some(revision(&repo, &own).to_string()));
    assert_eq!(revision(&repo, &own), 0);
    a.retire().unwrap();
    b.retire().unwrap();
}
