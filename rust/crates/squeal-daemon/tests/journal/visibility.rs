use super::*;

enum Cut {
    Settled,
    Results,
    Inventory,
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_growth_withdraws_pass_before_ack_and_through_delayed_writes() {
    for cut in [Cut::Settled, Cut::Results, Cut::Inventory] {
        let repo = Repo::live(DYNAMIC, true);
        let peer = repo.linked();
        let mut a = repo.start("local");
        let id = a.engine().worktree().to_owned();
        drive(&mut a, |j| {
            j.engine().pending_run().is_some_and(|r| {
                r.batch.files[0].decision == squeal_engine::outcomes::Decision::Accepted
            })
        });
        let old = a.engine().pending_run().unwrap().batch.files[0].key.clone();
        if !matches!(cut, Cut::Results) {
            assert!(commit(&mut a).is_empty());
            assert!(a.engine().status().files[0].current);
            assert!(!a.sync_shared().unwrap());
        }
        if matches!(cut, Cut::Inventory) {
            a.engine_mut().reconcile();
            drive(&mut a, |j| {
                matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
            });
        }
        if !matches!(cut, Cut::Settled) {
            repo.rollback(&mut a);
        }
        let mut b = repo.at(&peer, "linked");
        learned_inventory(&mut b);
        let before = repo.read(inventory::stamp);
        if !matches!(cut, Cut::Results) {
            repo.reader("journal/read.mjs", &[&id, &old, "pass"]);
        }
        before_ack(&repo, &mut b);
        assert_eq!(repo.read(inventory::stamp), before + 1);
        if !matches!(cut, Cut::Results) {
            repo.reader("journal/read.mjs", &[&id, &old, "unknown"]);
        }
        if !matches!(cut, Cut::Settled) {
            before_ack(&repo, &mut a);
            repo.reader("journal/read.mjs", &[&id, &old, "unknown"]);
            assert!(commit(&mut a).is_empty());
        } else {
            assert!(a.refresh_shared().unwrap());
        }
        assert!(!a.engine().control().ready);
        let known = repo.read(|tx| results::load(tx, &id));
        ready(&mut a);
        assert!(!a.refresh_shared().unwrap());
        let new = a.engine().status().files.remove(0);
        assert_ne!(new.key, old);
        assert!(!new.current);
        assert_eq!(new.known.as_ref(), Some(&known[0].1));
        repo.reader("journal/read.mjs", &[&id, &old, "stale"]);
        a.retire().unwrap();
        b.retire().unwrap();
        let mut c = repo.start("after");
        ready(&mut c);
        assert_eq!(new.key, c.engine().status().files[0].key);
        c.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn duplicate_learning_republishes_withdrawn_keys_once() {
    let repo = Repo::live(
        &DYNAMIC.replace(
            "path.basename(process.cwd())",
            "process.cwd().length ? 'repo' : 'peer'",
        ),
        true,
    );
    let peer = repo.linked();
    let mut a = repo.start("local");
    let mut b = repo.at(&peer, "linked");
    learned_inventory(&mut a);
    learned_inventory(&mut b);
    repo.rollback(&mut a);
    assert!(commit(&mut b).is_empty());
    let stamp = repo.read(inventory::stamp);
    let b_key = stored_key(&repo, &b).unwrap();
    before_ack(&repo, &mut a);
    assert!(stored_key(&repo, &a).is_none());
    assert_eq!(stored_key(&repo, &b).unwrap(), b_key);
    assert!(commit(&mut a).is_empty());
    assert!(!a.engine().control().ready);
    // `a` read the same: the store is only to hold its key again (032-1220).
    assert!(matches!(a.engine().pending(), Some((_, Write::Kept(..)))));
    assert!(settle(&mut a).is_empty());
    assert!(!a.refresh_shared().unwrap());
    let file = a.engine().status().files.remove(0);
    repo.reader(
        "journal/read.mjs",
        &[a.engine().worktree(), &file.key, "pass"],
    );
    assert!(!b.refresh_shared().unwrap());
    assert_eq!(repo.read(inventory::stamp), stamp);
    a.retire().unwrap();
    b.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn unrelated_growth_spares_current_and_delayed_inventory() {
    let repo = Repo::live(DYNAMIC, true);
    let peer = repo.linked();
    let config = peer.join("squeal.config.json");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace(r#""app""#, r#""other""#),
    )
    .unwrap();
    let mut a = repo.start("local");
    assert!(settle(&mut a).is_empty());
    let old = a.engine().status().files.remove(0).key;
    a.engine_mut().reconcile();
    drive(&mut a, |j| {
        matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
    });
    repo.rollback(&mut a);
    let before = repo.read(inventory::stamp);
    let mut b = repo.at(&peer, "linked");
    assert!(settle(&mut b).is_empty());
    assert!(repo.read(inventory::stamp) > before);
    repo.reader("journal/read.mjs", &[a.engine().worktree(), &old, "pass"]);
    before_ack(&repo, &mut a);
    repo.reader("journal/read.mjs", &[a.engine().worktree(), &old, "pass"]);
    assert!(commit(&mut a).is_empty());
    // The post-ack union must not cost this unrelated owner its next turn.
    assert!(a.engine().control().ready);
    assert!(a.engine().status().files[0].current);
    a.retire().unwrap();
    b.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_rollback_preserves_pass_then_same_file_keys_it_again() {
    peer_rollback(true);
}

/// 032-525: a read keys only the file that made it, by project and path.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_rollback_then_growth_of_another_file_preserves_pass() {
    peer_rollback(false);
}

fn peer_rollback(same: bool) {
    use squeal_daemon::writer::{Completion, Job, Priority};
    let repo = Repo::live(DYNAMIC, true);
    let peer = repo.linked();
    if !same {
        fs::rename(peer.join("x.test.mjs"), peer.join("y.test.mjs")).unwrap();
    }
    let mut a = repo.start("local");
    assert!(settle(&mut a).is_empty());
    let id = a.engine().worktree().to_owned();
    let old = a.engine().status().files.remove(0);
    let mut b = repo.at(&peer, "linked");
    learned_inventory(&mut b);
    let before = repo.read(inventory::stamp);
    let mut fault = repo
        .writer
        .submit(Job::new("fault", Priority::Ledger, move |tx| {
            // The last write of a withdrawal, or of a growth that takes nothing.
            let at = if same {
                "AFTER UPDATE ON main.known_states"
            } else {
                "AFTER UPDATE ON main.meta WHEN NEW.key='dev.inventory.growth'"
            };
            tx.execute_batch(&format!(
                "CREATE TEMP TRIGGER fail_peer {at}
             BEGIN SELECT RAISE(ABORT,'peer rollback'); END;",
            ))
        }))
        .unwrap();
    until(|| match fault.poll() {
        None => false,
        Some(Completion::Committed(())) => true,
        other => panic!("{other:?}"),
    });
    until(|| match b.poll(1000) {
        Ok(Progress::Pending) => false,
        Err(e) if e.to_string().contains("peer rollback") => true,
        Err(e) => panic!("unexpected error: {e}"),
        Ok(_) => panic!("acknowledged failed growth"),
    });
    b.retire().unwrap();
    assert_eq!(repo.read(inventory::stamp), before);
    assert!(!a.refresh_shared().unwrap());
    repo.reader("journal/read.mjs", &[&id, &old.key, "pass"]);
    // The failed job discarded its connection and the TEMP trigger.
    let mut c = repo.at(&peer, "retry");
    learned_inventory(&mut c);
    assert!(commit(&mut c).is_empty());
    assert_eq!(repo.read(inventory::stamp), before + 1);
    let stored = if same { "unknown" } else { "pass" };
    repo.reader("journal/read.mjs", &[&id, &old.key, stored]);
    assert_eq!(a.refresh_shared().unwrap(), same);
    ready(&mut a);
    let file = a.engine().status().files.remove(0);
    assert_eq!(file.known, old.known);
    // The new read is in the key of its own file, and in no other.
    assert_eq!(file.current, !same);
    assert_eq!(file.key == old.key, !same);
    if !same {
        repo.reader("journal/read.mjs", &[&id, &old.key, "pass"]);
    }
    a.retire().unwrap();
    c.retire().unwrap();
}
