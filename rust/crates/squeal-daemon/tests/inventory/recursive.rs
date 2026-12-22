//! Exercise inventory through the real writer, including durable restart evidence.
use crate::engine::journal as fixture;
use fixture::{Repo, ready, settle};
use squeal_daemon::{
    inventory::{Delta, load, stamp},
    journal::Journal,
};
use squeal_engine::{assembly::Write, outcomes::Outcome};
use squeal_json::array;
use std::fs;

fn listing_repo() -> Repo {
    let repo = Repo::live(
        r#"import test from 'node:test';
        import {readdirSync} from 'node:fs';
        test('lists', () => { readdirSync('data', {recursive:true}); });"#,
        true,
    );
    // node:test reports module loads, not directory reads. Seed a peer's observation.
    repo.fault_db()
        .execute_batch(
            r#"INSERT INTO meta(key,value) VALUES
      ('observed.app','{"x.test.mjs":["data/"]}'),
      ('dev.inventory.recursive.app','{"x.test.mjs":["data/"]}'),
      ('dev.inventory.growth','1');"#,
        )
        .unwrap();
    fs::create_dir_all(repo.root.join("data/sub")).unwrap();
    fs::write(repo.root.join("data/sub/a"), "file").unwrap();
    repo
}

fn snapshot(repo: &Repo) -> (String, String, i64) {
    repo.read(|tx| {
        tx.query_row(
            "SELECT key,closure_paths,(SELECT count(*) FROM runs) FROM test_file_keys
         JOIN test_files USING(project,path) WHERE path='x.test.mjs'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    })
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn recursive_listing_survives_removal_and_restart_without_another_run() {
    let repo = listing_repo();
    let mut live = repo.start("live");
    assert!(settle(&mut live).is_empty());
    let first = snapshot(&repo);
    let shared = repo.read(load);
    let observed = shared.observed.unwrap();
    let row = &observed["observed"][0];
    assert_eq!(row["directories"], array!["data", "data/sub"]);
    assert_eq!(row["recursive"], array!["data"]);
    assert!(shared.globs.is_empty());
    assert_eq!(first.1, r#"["data/","data/sub/","x.test.mjs"]"#);
    fs::remove_file(repo.root.join("data/sub/a")).unwrap();
    fs::remove_dir(repo.root.join("data/sub")).unwrap();
    live.engine_mut().reconcile();
    assert!(settle(&mut live).is_empty());
    let removed = snapshot(&repo);
    assert_eq!(live.engine().control().revision, 1);
    assert_ne!(removed.0, first.0);
    assert_eq!(removed.1, first.1);
    assert_eq!(removed.2, first.2 + 1);
    let pass = live.engine().status().files.remove(0).known.unwrap();
    assert!(!pass.states.is_empty());
    assert!(pass.states.iter().all(|s| s.outcome == Outcome::Pass));
    live.retire().unwrap();

    let mut restored = repo.start("restored");
    ready(&mut restored);
    assert_eq!(restored.engine().control().revision, 1);
    let hit = restored.engine().status().files.remove(0);
    assert_eq!(hit.key, removed.0);
    assert!(hit.current);
    assert_eq!(hit.known, Some(pass));
    restored.engine_mut().hold_until(None);
    assert!(settle(&mut restored).is_empty());
    assert_eq!(snapshot(&repo), removed);
    assert_eq!(repo.read(stamp), shared.stamp);
    restored.retire().unwrap();
}

/// 032-530. No ledger file names `data/empty`, so only the key can tell a
/// peer, which takes results by key, that its tree is another one.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_peer_shares_a_recursive_key_only_for_the_same_directories() {
    for same in [true, false] {
        let repo = listing_repo();
        let peer = repo.linked();
        fs::create_dir_all(peer.join("data/sub")).unwrap();
        fs::write(peer.join("data/sub/a"), "file").unwrap();
        for root in [&repo.root, &peer] {
            fs::create_dir(root.join("data/empty")).unwrap();
        }
        if !same {
            fs::create_dir(peer.join("data/empty/new")).unwrap();
        }
        let mut a = repo.start("local");
        settle(&mut a);
        let mut b = repo.at(&peer, "linked");
        ready(&mut b);
        let [own, other] = [&a, &b].map(|j| j.engine().status().files.remove(0).key);
        assert_eq!(own == other, same);
        a.retire().unwrap();
        b.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_directory_made_while_no_daemon_runs_is_not_current_after_the_restart() {
    let repo = listing_repo();
    fs::create_dir(repo.root.join("data/empty")).unwrap();
    let mut live = repo.start("live");
    settle(&mut live);
    let key = live.engine().status().files.remove(0).key;
    live.retire().unwrap();
    fs::create_dir(repo.root.join("data/empty/new")).unwrap();
    let mut restored = repo.start("restored");
    ready(&mut restored);
    let file = restored.engine().status().files.remove(0);
    assert!(!file.current);
    assert_ne!(file.key, key);
    restored.engine_mut().hold_until(None);
    settle(&mut restored);
    assert_eq!(snapshot(&repo).2, 2);
    restored.retire().unwrap();
}

fn next_inventory(j: &mut Journal) {
    assert!(
        fixture::drive(j, |j| matches!(
            j.engine().pending(),
            Some((_, Write::Inventory(_)))
        ))
        .is_empty()
    );
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_expansions_union_on_retry_and_are_not_republished() {
    let repo = listing_repo();
    let peer = repo.linked();
    fs::create_dir_all(peer.join("data/other")).unwrap();
    fs::write(peer.join("data/other/b"), "file").unwrap();
    for root in [&repo.root, &peer] {
        fs::create_dir(root.join("data/shared")).unwrap();
        fs::write(root.join("data/shared/file"), "both").unwrap();
    }
    let mut a = repo.start("local");
    let mut b = repo.at(&peer, "linked");
    next_inventory(&mut a);
    next_inventory(&mut b);
    assert!(a.engine().learned().is_none());
    let additions = a.engine().inventory_expansions().unwrap();
    assert_eq!(additions[0].1, ["data/shared/", "data/sub/"]);
    // Roll back after the actual metadata writes, then retry with a peer in between.
    let delta = Delta::capture(a.engine()).unwrap();
    let mut db = repo.fault_db();
    let tx = db.transaction().unwrap();
    assert_eq!(delta.merge(&tx).unwrap().after, 2);
    tx.rollback().unwrap();
    let prior = repo.read(load);
    assert_eq!(prior.stamp, 1);
    assert_eq!(
        prior.observed.unwrap()["observed"][0]["directories"],
        array!["data"]
    );
    repo.rollback(&mut a);
    assert!(fixture::commit(&mut b).is_empty());
    assert_eq!(repo.read(stamp), 2);
    assert_eq!(a.engine().inventory_expansions().unwrap(), additions);
    assert!(fixture::commit(&mut a).is_empty());
    assert!(a.engine().inventory_expansions().is_err());
    assert!(!a.engine().control().ready);
    assert!(b.sync_shared().unwrap());
    let shared = repo.read(load);
    assert_eq!(shared.stamp, 3);
    let observed = shared.observed.unwrap();
    let row = &observed["observed"][0];
    assert_eq!(
        row["directories"],
        array!["data", "data/other", "data/shared", "data/sub"]
    );
    assert_eq!(row["recursive"], array!["data"]);
    assert!(shared.globs.is_empty());
    for owner in [&mut a, &mut b] {
        next_inventory(owner);
        assert!(owner.engine().inventory_expansions().unwrap().is_empty());
        assert!(fixture::commit(owner).is_empty());
        assert!(!owner.sync_shared().unwrap());
        assert_eq!(repo.read(stamp), 3);
    }
    let key = a.engine().status().files.remove(0).key;
    a.retire().unwrap();
    b.retire().unwrap();
    let mut restarted = repo.start("restart");
    ready(&mut restarted);
    assert_eq!(restarted.engine().status().files[0].key, key);
    assert_eq!(repo.read(stamp), 3);
    restarted.retire().unwrap();
}
