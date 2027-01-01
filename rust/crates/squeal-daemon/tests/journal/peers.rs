use super::fixture::*;
use squeal_daemon::{
    inventory,
    journal::{Journal, Progress},
    ledger, results,
};
use squeal_engine::assembly::Write;
use std::{fs, io::ErrorKind};

fn learned_inventory(j: &mut Journal) {
    assert!(
        drive(j, |j| j.engine().learned().is_some()
            && matches!(
                j.engine().pending(),
                Some((_, Write::Inventory(_)))
            ))
        .is_empty()
    );
}

const DYNAMIC: &str = r#"import test from 'node:test';
import path from 'node:path';
test('loads', async () => {
  const name = path.basename(process.cwd());
  await import('./' + name + '.mjs');
});"#;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_growth_after_quiet_noop_commit_defers_listing_at_ack() {
    let repo = Repo::live(DYNAMIC, true);
    let peer = repo.linked();
    let mut a = repo.start("quiet");
    assert!(settle(&mut a).is_empty());
    assert!(a.engine_mut().quiet().unwrap());
    a.engine_mut().step(30001, 31001).unwrap();
    assert!(matches!(
        a.engine().pending(),
        Some((_, Write::Revision(_)))
    ));
    assert!(!a.engine().pending_pass_changed());
    before_ack(&repo, &mut a);
    assert!(stored_key(&repo, &a).is_some());

    let mut b = repo.at(&peer, "linked");
    learned_inventory(&mut b);
    let stamp = repo.read(inventory::stamp);
    assert!(commit(&mut b).is_empty());
    assert_eq!(repo.read(inventory::stamp), stamp + 1);
    assert!(stored_key(&repo, &a).is_none());
    assert!(a.engine().control().quiet);
    assert!(commit(&mut a).is_empty());
    assert!(a.engine().control().quiet);
    assert!(!a.engine().can_compare_asleep());
    assert!(!a.engine_mut().confirm_inputs(31002).unwrap());
    assert!(a.engine_mut().look_after_rest());
    assert!(!a.engine().control().quiet);
    assert!(!a.engine().control().ready);
    assert!(!a.refresh_shared().unwrap());
    assert!(stored_key(&repo, &a).is_none());
    a.retire().unwrap();
    b.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_commits_between_capture_and_retry_reconcile_the_union_before_completion() {
    let repo = Repo::live(DYNAMIC, true);
    let peer = repo.linked();
    let mut a = repo.start("local");
    let mut b = repo.at(&peer, "linked");
    learned_inventory(&mut a);
    learned_inventory(&mut b);
    let token = a.engine().pending().unwrap().0;
    let before = repo.read(inventory::stamp);
    repo.rollback(&mut a);
    assert_eq!(repo.read(inventory::stamp), before);
    assert!(commit(&mut b).is_empty());
    assert_eq!(repo.read(inventory::stamp), before + 1);
    assert_eq!(a.sync_shared().unwrap_err().kind(), ErrorKind::WouldBlock);
    assert_eq!(a.engine().pending().unwrap().0, token);
    before_ack(&repo, &mut a);
    // Missed B's stamp, even though A itself also added evidence.
    for j in [&a, &b] {
        assert!(stored_key(&repo, j).is_none());
    }
    assert!(commit(&mut a).is_empty());
    // Both commits grew the set. Adopting our own after-stamp would leave A ready.
    assert!(!a.engine().control().ready);
    assert!(b.sync_shared().unwrap());
    assert!(!b.engine().control().ready);
    assert!(!b.sync_shared().unwrap());
    let shared = repo.read(inventory::load);
    assert_eq!(shared.stamp, before + 2);
    let text = squeal_json::to_string(&shared.observed.unwrap());
    for path in ["repo.mjs", "peer.mjs"] {
        assert!(text.contains(path), "{text}");
    }
    let stored: i64 = repo.read(|tx| {
        tx.query_row(
            "SELECT updated_at FROM test_files WHERE updated_by=?",
            [a.engine().worktree()],
            |r| r.get(0),
        )
    });
    assert_eq!(stored, 1000, "retry did not recapture at 9999");
    result(&mut a);
    assert_eq!(
        a.engine().pending_run().unwrap().batch.files[0].decision,
        squeal_engine::outcomes::Decision::Accepted
    );
    // Neither the peer's read nor its own has moved here, so the first run
    // is stored under the key that names both (032-671).
    assert!(commit(&mut a).is_empty());
    let hot = a.engine().status().files.remove(0);
    assert!(hot.current);
    assert_eq!(stored_key(&repo, &a).as_deref(), Some(&*hot.key));
    a.retire().unwrap();
    b.retire().unwrap();
    let mut restarted = repo.start("restored");
    ready(&mut restarted);
    let restored = restarted.engine().status().files.remove(0);
    assert_eq!((restored.key, restored.current), (hot.key, true));
    restarted.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn inventory_cut_and_peer_pass_cannot_change_local_provenance() {
    let repo = Repo::live(PASS, true);
    let peer = repo.linked();
    let mut a = repo.start("original");
    assert!(settle(&mut a).is_empty());
    let id = a.engine().worktree().to_owned();
    let original = a.engine().status().files.remove(0);
    a.retire().unwrap();
    for root in [&repo.root, &peer] {
        fs::write(root.join("x.test.mjs"), format!("{PASS}\n// B")).unwrap();
    }
    let mut cut = repo.start("cut");
    assert!(
        drive(&mut cut, |j| matches!(
            j.engine().pending(),
            Some((_, Write::Inventory(_)))
        ))
        .is_empty()
    );
    assert!(repo.read(|tx| ledger::load(tx, &id)).exact.is_none());
    assert!(matches!(cut.poll(1000).unwrap(), Progress::Pending));
    cut.retire().unwrap();
    assert!(repo.read(|tx| ledger::load(tx, &id)).exact.is_some());
    repo.reader("results/read.mjs", &[&id, &original.key, "stale"]);
    let mut b = repo.at(&peer, "foreign");
    assert!(settle(&mut b).is_empty());
    let other = b.engine().status().files.remove(0);
    assert_eq!(
        other.known.as_ref().unwrap().recorded_at,
        original.known.as_ref().unwrap().recorded_at
    );
    assert_ne!(other.key, original.key);
    let mut recovered = repo.start("after");
    ready(&mut recovered);
    let file = recovered.engine().status().files.remove(0);
    assert_eq!(file.key, other.key);
    assert!(!file.current);
    assert_eq!(file.known, original.known);
    recovered.retire().unwrap();
    fs::remove_file(repo.root.join("x.test.mjs")).unwrap();
    let mut removed = repo.start("gone");
    ready(&mut removed);
    assert!(removed.engine().status().files.is_empty());
    assert!(repo.read(|tx| results::load(tx, &id)).is_empty());
    assert_eq!(
        repo.read(|tx| results::load(tx, b.engine().worktree()))[0].1,
        other.known.unwrap()
    );
    removed.retire().unwrap();
    b.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_glob_growth_after_commit_before_ack_matches_recovery() {
    use squeal_daemon::writer::{Completion, Job, Priority};
    let repo = Repo::live(PASS, true);
    let mut a = repo.start("committing");
    result(&mut a);
    let key = a.engine().pending_run().unwrap().batch.files[0].key.clone();
    let before = repo.writer.stats().commits;
    assert!(matches!(a.poll(1000).unwrap(), Progress::Pending));
    until(|| repo.writer.stats().commits > before);
    // node:test doesn't report module globs. Supply the other runner's
    // committed metadata in the gap between the real result and its ack.
    let mut ticket = repo
        .writer
        .submit(Job::new("peer", Priority::Ledger, |tx| {
            let stamp = inventory::stamp(tx)?;
            tx.execute(
                "INSERT INTO meta(key,value) VALUES ('globListings.app',?)",
                [r#"{"x.test.mjs":["./","nested/"]}"#],
            )?;
            tx.execute(
                "INSERT OR REPLACE INTO meta(key,value) VALUES ('dev.inventory.growth',?)",
                [(stamp + 1).to_string()],
            )?;
            Ok(())
        }))
        .unwrap();
    until(|| match ticket.poll() {
        None => false,
        Some(Completion::Committed(())) => true,
        other => panic!("{other:?}"),
    });
    assert!(commit(&mut a).is_empty());
    assert!(!a.engine().control().ready);
    ready(&mut a);
    let hot = a.engine().status().files.remove(0);
    assert_ne!(hot.key, key);
    assert_eq!(hot.known.as_ref().unwrap().key.as_ref(), Some(&key));
    assert!(!hot.current);
    a.retire().unwrap();
    let mut b = repo.start("restoring");
    ready(&mut b);
    assert_eq!(b.engine().status().files[0].key, hot.key);
    b.retire().unwrap();
}

fn before_ack(repo: &Repo, j: &mut Journal) {
    let commits = repo.writer.stats().commits;
    assert!(matches!(j.poll(9999).unwrap(), Progress::Pending));
    until(|| repo.writer.stats().commits > commits);
}

fn stored_key(repo: &Repo, j: &Journal) -> Option<String> {
    repo.read(|tx| {
        tx.query_row(
            "SELECT key FROM test_file_keys WHERE worktree_id=? AND path='x.test.mjs'",
            [j.engine().worktree()],
            |r| r.get(0),
        )
    })
}

#[path = "visibility.rs"]
mod visibility;

#[path = "asleep.rs"]
mod asleep;

#[path = "carried.rs"]
mod carried;
#[path = "imported.rs"]
mod imported;
