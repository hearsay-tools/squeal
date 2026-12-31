//! 032-1130: three linked roots catch up on the same keys.
use super::*;
use crate::engine::wait;

#[test]
#[ignore = "requires paired Node executables"]
fn linked_roots_share_the_baseline() {
    let test = r#"import test from 'node:test';
import {appendFileSync} from 'node:fs';
import {setTimeout} from 'node:timers/promises';
test('works',async()=>{
 appendFileSync('../starts',import.meta.url.split('/').pop()+'\n');
 await setTimeout(200);
});"#;
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}}}"#
    );
    fs::write(repo.root.join("squeal.config.json"), config).unwrap();
    fs::write(repo.root.join(".gitignore"), "node_modules/\n").unwrap();
    for n in 0..12 {
        fs::write(repo.root.join(format!("{n}.test.mjs")), test).unwrap();
    }
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "files"]);
    let roots = [
        repo.root.clone(),
        repo.linked(),
        repo.root.parent().unwrap().join("third"),
    ];
    crate::common::git(
        &repo.root,
        &["worktree", "add", "-q", "--detach", "../third"],
    );
    for root in &roots {
        fs::create_dir(root.join("node_modules")).unwrap();
    }
    let h = Hosted::new(repo, "share", 4);
    let handles = roots.map(|root| h.start(&root).unwrap());
    for handle in &handles {
        wait(|| {
            let files = handle.status(true, end()).unwrap().detail.unwrap().files;
            files.len() == 12 && files.iter().all(|f| f.current)
        });
    }
    let starts = fs::read_to_string(h.repo.root.parent().unwrap().join("starts")).unwrap();
    for handle in handles {
        assert!(!retire(&handle).failed);
    }
    assert_eq!(h.finish(), Health::Ended);
    // Two roots can still pick the last files at once. Allow one repeat
    // per sibling, but require every distinct file and not three full runs.
    assert!((12..=14).contains(&starts.lines().count()), "{starts}");
    assert_eq!(
        starts
            .lines()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        12
    );
}

fn pair(label: &str, body: &str) -> (Hosted, PathBuf, PathBuf) {
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}}}"#
    );
    fs::write(repo.root.join("squeal.config.json"), config).unwrap();
    let test = format!(
        r#"import test from 'node:test';
import {{appendFileSync,existsSync}} from 'node:fs';
import {{setTimeout}} from 'node:timers/promises';
test('works',async()=>{{
 const here = import.meta.dirname.split('/').pop();
 appendFileSync('../starts',here+'\n');
 {body}
}});"#
    );
    fs::write(repo.root.join("x.test.mjs"), test).unwrap();
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "files"]);
    let peer = repo.linked();
    let starts = peer.parent().unwrap().join("starts");
    for root in [&repo.root, &peer] {
        fs::create_dir(root.join("node_modules")).unwrap();
    }
    (Hosted::new(repo, label, 4), peer, starts)
}

fn current(handle: &Handle) -> bool {
    let files = handle.status(true, end()).unwrap().detail.unwrap().files;
    files.len() == 1 && files[0].current
}

const BLOCK: &str = "while (here==='repo' && !existsSync('../go')) await setTimeout(50);";

#[test]
#[ignore = "requires paired Node executables"]
fn stopping_a_claimant_releases_its_key_without_a_result() {
    let (h, peer, starts) = pair("stops", BLOCK);
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| starts.exists());
    let other = h.start(&peer).unwrap();
    wait(|| {
        !other
            .status(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files
            .is_empty()
    });
    std::thread::sleep(Duration::from_millis(300));
    assert_eq!(fs::read_to_string(&starts).unwrap(), "repo\n");
    assert!(!retire(&owner).failed);
    wait(|| current(&other));
    assert_eq!(fs::read_to_string(&starts).unwrap(), "repo\npeer\n");
    assert!(!retire(&other).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables"]
fn fresh_stable_claim_holds_until_heartbeat_expires() {
    let (h, peer, starts) = pair("stable", BLOCK);
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| starts.exists());
    assert!(!retire(&owner).failed);
    let db = h.repo.fault_db();
    let root = id(&h.repo.root);
    db.execute("UPDATE worktrees SET daemon_socket='sock',daemon_heartbeat_interval_ms=5000,daemon_heartbeat_at=unixepoch()*1000 WHERE id=?",[&root]).unwrap();
    assert_eq!(
        db.execute(
            "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=? AND key IS NOT NULL",
            [&root]
        )
        .unwrap(),
        1
    );
    let other = h.start(&peer).unwrap();
    wait(|| {
        !other
            .status(true, end())
            .unwrap()
            .detail
            .unwrap()
            .files
            .is_empty()
    });
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(fs::read_to_string(&starts).unwrap(), "repo\n");
    db.execute(
        "UPDATE worktrees SET daemon_heartbeat_at=0 WHERE id=?",
        [root],
    )
    .unwrap();
    wait(|| current(&other));
    assert_eq!(fs::read_to_string(&starts).unwrap(), "repo\npeer\n");
    assert!(!retire(&other).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_peer_failure_needs_a_run_here() {
    let (h, peer, starts) = pair(
        "failure",
        "await setTimeout(300); if(here==='repo') throw Error('local');",
    );
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| starts.exists());
    let other = h.start(&peer).unwrap();
    wait(|| current(&other));
    assert!(
        fs::read_to_string(&starts)
            .unwrap()
            .lines()
            .any(|r| r == "peer")
    );
    assert!(!retire(&owner).failed);
    assert!(!retire(&other).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables"]
fn named_wait_does_not_wait_for_the_peer_to_finish() {
    let (h, peer, starts) = pair("named", BLOCK);
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| starts.exists());
    let other = h.start(&peer).unwrap();
    wait(|| {
        other
            .request(
                vec![squeal_store::repos::TestFileRef::new("app", "x.test.mjs")],
                5000,
                end(),
            )
            .is_ok()
    });
    wait(|| current(&other));
    assert_eq!(fs::read_to_string(&starts).unwrap(), "repo\npeer\n");
    assert!(!retire(&owner).failed);
    assert!(!retire(&other).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_killed_daemons_running_row_is_not_a_live_claim() {
    let (h, peer, starts) = pair("killed", BLOCK);
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| starts.exists());
    assert!(!retire(&owner).failed);
    assert_eq!(h.repo.fault_db().execute("UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=? AND key IS NOT NULL",[id(&h.repo.root)]).unwrap(),1);
    let other = h.start(&peer).unwrap();
    wait(|| current(&other));
    assert_eq!(fs::read_to_string(&starts).unwrap(), "repo\npeer\n");
    // The restart's first inventory replaces that abandoned row before
    // dispatch. It may now consume the peer's result.
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| current(&owner));
    assert_eq!(claim(&h.repo, &h.repo.root), None);
    assert!(!retire(&owner).failed);
    assert!(!retire(&other).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables"]
fn status_gets_the_wait_only_for_the_queued_key_and_ps_gets_one_count() {
    let (h, peer, starts) = pair("claim-status", BLOCK);
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| starts.exists());
    let other = h.start(&peer).unwrap();
    let row = || {
        h.repo.read(|tx| {
            tx.query_row(
                "SELECT value FROM meta WHERE key=?",
                [format!("claim-wait:{}", id(&peer))],
                |r| r.get::<_, String>(0),
            )
            .optional()
        })
    };
    wait(|| row() == Some(format!("1:{}", id(&h.repo.root))));
    let status = other
        .checkpoint(crate::daemon::socket::Checkpoint::report(), end())
        .unwrap();
    assert_eq!(
        status["queue"]["claims"]["0"].as_str(),
        Some(id(&h.repo.root).as_str())
    );
    assert!(!retire(&owner).failed);
    wait(|| current(&other));
    wait(|| row().is_none());
    assert!(!retire(&other).failed);
    assert_eq!(h.finish(), Health::Ended);
}

#[test]
#[ignore = "requires paired Node executables"]
fn the_same_edit_in_two_roots_does_not_wait() {
    let (h, peer, starts) = pair("same-edit", "// first");
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| current(&owner));
    let other = h.start(&peer).unwrap();
    wait(|| current(&other));
    let file = h.repo.root.join("x.test.mjs");
    let edited = fs::read_to_string(&file)
        .unwrap()
        .replace("// first", BLOCK);
    assert!(edited.contains(BLOCK));
    fs::write(&file, &edited).unwrap();
    wait(|| fs::read_to_string(&starts).unwrap().lines().count() == 2);
    fs::write(peer.join("x.test.mjs"), &edited).unwrap();
    wait(|| fs::read_to_string(&starts).unwrap().lines().count() == 3);
    assert_eq!(fs::read_to_string(starts).unwrap(), "repo\nrepo\npeer\n");
    assert!(!retire(&owner).failed);
    assert!(!retire(&other).failed);
    assert_eq!(h.finish(), Health::Ended);
}
