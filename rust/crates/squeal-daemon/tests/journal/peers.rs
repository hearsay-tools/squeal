use super::fixture::*;
use squeal_daemon::{
    inventory,
    journal::{Journal, Progress},
    ledger, results,
};
use squeal_engine::assembly::Write;
use squeal_store::StoreKind;
use std::{fs, io::ErrorKind, process::Command};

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
        squeal_engine::outcomes::Decision::Stale
    );
    assert!(commit(&mut a).is_empty());
    let hot = a.engine().status().files.remove(0);
    assert!(!hot.current);
    a.retire().unwrap();
    b.retire().unwrap();
    let mut restarted = repo.start("restored");
    ready(&mut restarted);
    assert_eq!(restarted.engine().status().files[0].key, hot.key);
    restarted.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn settled_owner_checks_peer_growth_before_fresh_reply() {
    let repo = Repo::live(DYNAMIC, true);
    let peer = repo.linked();
    let mut a = repo.start("steady");
    assert!(settle(&mut a).is_empty());
    let old = a.engine().status().files.remove(0);
    assert!(!a.sync_shared().unwrap());
    let mut b = repo.at(&peer, "later");
    assert!(settle(&mut b).is_empty());
    assert!(a.refresh_shared().unwrap());
    assert!(!a.engine().control().ready);
    ready(&mut a);
    assert!(!a.refresh_shared().unwrap());
    let new = a.engine().status().files.remove(0);
    assert_ne!(new.key, old.key);
    assert!(!new.current);
    assert_eq!(new.known, old.known);
    a.retire().unwrap();
    b.retire().unwrap();
    let mut c = repo.start("after");
    ready(&mut c);
    assert_eq!(new.key, c.engine().status().files[0].key);
    c.retire().unwrap();
}

// 64's reader opens the same scratch store through the TS repositories and classOf.
fn frozen_reader(repo: &Repo, id: &str, key: &str) {
    let mut child = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .env_clear()
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/results/read.mjs"
        ))
        .arg(repo.scratch.database(StoreKind::Main).unwrap())
        .args([id, key, "stale"])
        .spawn()
        .unwrap();
    let start = std::time::Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            break;
        }
        if start.elapsed() > std::time::Duration::from_secs(8) {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("reader timeout");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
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
    frozen_reader(&repo, &id, &original.key);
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
