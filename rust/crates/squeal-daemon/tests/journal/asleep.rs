//! 032-1092: another worktree's new inputs cost a listing only on use.
use super::*;

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn one_new_read_leaves_five_worktrees_at_rest() {
    let repo = Repo::live(PASS, true);
    let peer = repo.linked();
    let mut sleepers = vec![];
    for n in 0..5 {
        let path = format!("../rest{n}");
        crate::common::git(&repo.root, &["worktree", "add", "-q", "--detach", &path]);
        let root = repo.root.parent().unwrap().join(format!("rest{n}"));
        fs::create_dir(root.join("node_modules")).unwrap();
        let mut j = repo.at(&root, &format!("sleep{n}"));
        settle(&mut j);
        assert!(j.engine_mut().quiet().unwrap());
        assert!(j.engine().can_compare_asleep());
        sleepers.push(j);
    }
    fs::write(peer.join("x.test.mjs"), DYNAMIC).unwrap();
    let mut b = repo.at(&peer, "reader");
    learned_inventory(&mut b);
    before_ack(&repo, &mut b);
    for mut j in sleepers {
        // Already withdrawn, before the writer's ack or the reader's sync.
        assert!(stored_key(&repo, &j).is_none());
        assert!(j.sync_shared().unwrap());
        j.engine_mut().step(2, 1002).unwrap();
        let c = j.engine().control();
        assert!(c.quiet && c.missed && c.hosts == 0 && !c.pending);
        assert!(!j.engine().can_compare_asleep());
        assert!(!j.engine().hook_view().files().next().unwrap().current);
        j.retire().unwrap();
    }
    b.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn neither_a_hook_nor_a_restart_can_reuse_a_pass_from_before_the_read() {
    for restart in [false, true] {
        let repo = Repo::live(DYNAMIC, true);
        let peer = repo.linked();
        fs::write(repo.root.join("peer.mjs"), "export default 2;").unwrap();
        let mut a = repo.start("sleep");
        settle(&mut a);
        let old = a.engine().status().files.remove(0);
        let id = a.engine().worktree().to_owned();
        let mut b = repo.at(&peer, "reader");
        learned_inventory(&mut b);
        // Growth lands just as the runner closes, before the next owner turn.
        commit(&mut b);
        assert!(a.engine_mut().quiet().unwrap());
        assert!(a.sync_shared().unwrap());
        assert!(a.engine().control().quiet);
        repo.reader("journal/read.mjs", &[&id, &old.key, "unknown"]);
        if restart {
            a.retire().unwrap();
            a = repo.start("again");
        } else {
            assert!(!a.engine_mut().confirm_inputs(1001).unwrap());
            assert!(a.engine_mut().look_after_rest());
        }
        ready(&mut a);
        let now = a.engine().status().files.remove(0);
        assert_ne!(now.key, old.key);
        assert!(!now.current);
        assert!(!a.engine().hook_view().files().next().unwrap().current);
        repo.reader("journal/read.mjs", &[&id, &old.key, "stale"]);
        a.retire().unwrap();
        b.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_edit_of_the_new_input_runs_its_test_on_wake() {
    for ignored in [false, true] {
        let repo = Repo::live(PASS, true);
        let peer = repo.linked();
        let path = if ignored {
            "cache/peer.mjs"
        } else {
            "peer.mjs"
        };
        if ignored {
            for root in [&repo.root, &peer] {
                fs::write(root.join(".gitignore"), "node_modules/\ncache/\n").unwrap();
                fs::create_dir(root.join("cache")).unwrap();
                fs::write(root.join(path), "export default 1;").unwrap();
            }
        }
        let read = if ignored {
            DYNAMIC.replace("'./'", "'./cache/'")
        } else {
            DYNAMIC.into()
        };
        fs::write(peer.join("x.test.mjs"), read).unwrap();
        let mut a = repo.start("sleep");
        settle(&mut a);
        assert!(a.engine_mut().quiet().unwrap());
        let mut b = repo.at(&peer, "reader");
        learned_inventory(&mut b);
        commit(&mut b);
        assert!(a.sync_shared().unwrap());
        assert!(a.engine().control().quiet);
        fs::write(repo.root.join(path), "export default 2;").unwrap();
        let mut now = 1;
        if ignored {
            for t in [10, 200, 500] {
                a.engine_mut().step(t, 1000).unwrap();
                assert!(a.engine().control().quiet && a.engine().pending().is_none());
            }
            now = 500;
            assert!(a.engine_mut().look_after_rest());
        } else {
            until(|| {
                now += 25;
                a.engine_mut().step(now, 1000).unwrap();
                !a.engine().control().quiet || a.engine().pending().is_some()
            });
        }
        drive_at(&mut a, now, |a| a.engine().pending_run().is_some());
        let run = a.engine().pending_run().unwrap();
        assert_eq!(run.batch.files[0].file.path, "x.test.mjs");
        assert_eq!(
            run.batch.files[0].decision,
            squeal_engine::outcomes::Decision::Accepted
        );
        a.retire().unwrap();
        b.retire().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn both_reads_count_whether_the_second_lands_at_rest_or_during_wake() {
    for waking in [false, true] {
        let repo = Repo::live(DYNAMIC, true);
        let peer = repo.linked();
        crate::common::git(
            &repo.root,
            &["worktree", "add", "-q", "--detach", "../third"],
        );
        let third = peer.with_file_name("third");
        fs::create_dir(third.join("node_modules")).unwrap();
        for root in [&repo.root, &third] {
            fs::write(root.join("third.mjs"), "export default 3;").unwrap();
        }
        let mut a = repo.start("sleep");
        settle(&mut a);
        assert!(a.engine_mut().quiet().unwrap());
        let mut b = repo.at(&peer, "reader");
        learned_inventory(&mut b);
        commit(&mut b);
        assert!(a.sync_shared().unwrap());
        let mut c = repo.at(&third, "other");
        learned_inventory(&mut c);
        if waking {
            assert!(a.engine_mut().look_after_rest());
            drive(&mut a, |j| {
                matches!(j.engine().pending(), Some((_, Write::Inventory(_))))
            });
            before_ack(&repo, &mut a);
        }
        commit(&mut c);
        if waking {
            commit(&mut a);
            assert!(!a.engine().control().ready);
        } else {
            assert!(a.sync_shared().unwrap());
            assert!(a.engine_mut().look_after_rest());
        }
        ready(&mut a);
        for path in ["peer.mjs", "third.mjs"] {
            let key = stored_key(&repo, &a).unwrap();
            fs::write(repo.root.join(path), "export default 4;").unwrap();
            a.engine_mut().reconcile();
            ready(&mut a);
            assert_ne!(stored_key(&repo, &a).unwrap(), key, "{path}");
        }
        for j in [a, b, c] {
            j.retire().unwrap();
        }
    }
}

/// The peer alone cannot start a lookup-only miss. A real edit here, before
/// or after the read, must still start it, even with a restart before use.
#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn peer_waking_only_owes_local_edits_even_across_a_restart() {
    for restart in [false, true] {
        for edit in [None, Some("before"), Some("after")] {
            let repo = Repo::live(PASS, false);
            let peer = repo.linked();
            fs::write(peer.join("x.test.mjs"), DYNAMIC).unwrap();
            let mut a = repo.start("sleep");
            ready(&mut a);
            let old = a.engine().status().files.remove(0);
            assert_eq!(old.phase, None);
            assert!(a.engine_mut().quiet().unwrap());
            let change =
                || fs::write(repo.root.join("x.test.mjs"), format!("{PASS}\n// edit")).unwrap();
            if edit == Some("before") {
                change();
            }
            let mut b = repo.at(&peer, "reader");
            drive(&mut b, |j| j.engine().control().ready);
            b.engine_mut().request(&[old.file], 60_000).unwrap();
            learned_inventory(&mut b);
            commit(&mut b);
            assert!(a.sync_shared().unwrap());
            assert!(a.engine().control().quiet);
            if edit == Some("after") {
                change();
            }
            if restart {
                a.retire().unwrap();
                a = repo.start("again");
            } else {
                assert!(a.engine_mut().look_after_rest());
            }
            ready(&mut a);
            let now = a.engine().status().files.remove(0);
            assert_ne!(now.key, old.key);
            assert!(!now.current);
            assert_eq!(
                now.phase,
                edit.map(|_| squeal_scheduler::Phase::Queued),
                "{edit:?} restart={restart}"
            );
            if edit.is_some() {
                a.engine_mut().hold_until(None);
                settle(&mut a);
            }
            a.retire().unwrap();
            b.retire().unwrap();
        }
    }
}
