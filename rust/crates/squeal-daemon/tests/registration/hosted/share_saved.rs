//! Review of 032-1233: a queue left by a restart, a save elsewhere, then the peer's result.
use super::*;
use crate::engine::wait;

#[test]
#[ignore = "requires paired Node executables"]
fn a_peers_result_after_a_save_pays_the_queue() {
    saved(false);
}

/// This worktree still runs a slow test when the peer's result comes; the listing of the save finds it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_save_beside_a_slow_test_pays_the_queue() {
    saved(true);
}

fn saved(slow: bool) {
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}}}"#
    );
    fs::write(repo.root.join("squeal.config.json"), config).unwrap();
    let x = "import test from 'node:test';
import {appendFileSync,existsSync} from 'node:fs';
import {setTimeout} from 'node:timers/promises';
test('works',async()=>{
 const here = import.meta.dirname.split('/').pop();
 appendFileSync('../starts',here+'\\n');
 while (here==='repo' && !existsSync('../go')) await setTimeout(50);
});";
    fs::write(repo.root.join("x.test.mjs"), x).unwrap();
    let y = "import test from 'node:test';import {y} from './src.mjs';test('y',()=>{if(!y)throw 1});\n";
    let src = "export const y = 1;\n";
    fs::write(repo.root.join("src.mjs"), src).unwrap();
    fs::write(repo.root.join("y.test.mjs"), y).unwrap();
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "files"]);
    let peer = repo.linked();
    let up = peer.parent().unwrap().to_owned();
    for root in [&repo.root, &peer] {
        fs::create_dir(root.join("node_modules")).unwrap();
    }
    let h = Hosted::new(repo, "saved", 4);
    let rows = |what: &str| {
        let rows: Vec<String> = h.repo.read(|tx| {
            tx.prepare("SELECT path||' key='||coalesce(substr(key,1,8),'-')||' rev='||k.revision||' pending='||coalesce(pending,'-')||
              ' last='||coalesce((SELECT max(number) FROM revisions r WHERE r.worktree_id=k.worktree_id),0)||
              ' listed='||coalesce((SELECT value FROM meta WHERE key='dev.ledger.'||k.worktree_id||'.listed'),'-')
              FROM test_file_keys k WHERE worktree_id=? ORDER BY path")?
                .query_map([id(&peer)], |r| r.get(0))?.collect()
        });
        eprintln!("ROWS {what}: {rows:?}");
        rows
    };
    let waits = || {
        h.repo.read(|tx| {
            tx.query_row(
                "SELECT value FROM meta WHERE key=?",
                [format!("claim-wait:{}", id(&peer))],
                |r| r.get::<_, String>(0),
            )
            .optional()
        }) == Some(format!("1:{}", id(&h.repo.root)))
    };
    let current = |handle: &Handle, path: &str| {
        let files = handle.status(true, end()).unwrap().detail.unwrap().files;
        files.iter().any(|f| f.current && f.file.path == path)
    };
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| fs::read_to_string(up.join("starts")).is_ok_and(|s| s == "repo\n"));
    let other = h.start(&peer).unwrap();
    wait(waits);
    rows("first session waits");
    assert!(!retire(&other).failed);
    rows("stopped");
    let other = h.start(&peer).unwrap();
    wait(|| current(&other, "y.test.mjs"));
    wait(waits);
    std::thread::sleep(Duration::from_secs(1));
    if slow {
        let s = x.replace("here==='repo' && !existsSync('../go')", "!existsSync('../go2')").replace("here+'\\n'", "'slow\\n'");
        assert!(s.contains("go2"));
        fs::write(peer.join("a_slow.test.mjs"), s).unwrap();
        wait(|| fs::read_to_string(up.join("starts")).unwrap().contains("slow"));
        std::thread::sleep(Duration::from_secs(1));
        rows("the slow test runs");
        fs::write(up.join("go"), "").unwrap();
        wait(|| current(&owner, "x.test.mjs"));
        std::thread::sleep(Duration::from_secs(1));
        rows("the peer has x");
    }
    let find = |r: &[String]| r.iter().find(|r| r.starts_with("x.test")).unwrap().clone();
    let before = [find(&rows("before the save"))];
    assert!(before[0].contains("pending=queued"), "{before:?}");
    fs::write(peer.join("src.mjs"), format!("{src}// saved\n")).unwrap();
    wait(|| {
        let r = h.repo.read(|tx| {
            tx.query_row("SELECT coalesce(max(number),0) FROM revisions WHERE worktree_id=?", [id(&peer)], |r| r.get::<_, i64>(0))
        });
        !before[0].contains(&format!("last={r} ")) && current(&other, "y.test.mjs")
    });
    std::thread::sleep(Duration::from_secs(2));
    rows("after a save of src.mjs");
    fs::write(up.join("go"), "").unwrap();
    wait(|| current(&other, "x.test.mjs"));
    rows("x is current here");
    if slow {
        std::thread::sleep(Duration::from_secs(3));
        rows("3 s later, the slow test still runs");
        fs::write(up.join("go2"), "").unwrap();
        wait(|| current(&other, "a_slow.test.mjs"));
    }
    let mut after = vec![];
    for _ in 0..30 {
        after = vec![find(&rows("later"))];
        if after[0].contains("pending=-") {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
    eprintln!("STARTS {:?}", fs::read_to_string(up.join("starts")).unwrap());
    assert!(!retire(&other).failed);
    assert!(!retire(&owner).failed);
    assert_eq!(h.finish(), Health::Ended);
    assert!(after[0].contains("pending=-"), "still queued 30 s after its result: {after:?}");
}
