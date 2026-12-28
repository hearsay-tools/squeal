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
