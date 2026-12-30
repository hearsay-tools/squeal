//! Review of 032-1233: a queue left by a restart, a save elsewhere, then the peer's result.
use super::*;
use crate::engine::wait;

#[test]
#[ignore = "requires paired Node executables"]
fn a_peers_result_after_a_save_pays_the_queue() {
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
            tx.prepare("SELECT path||' key='||coalesce(substr(key,1,8),'-')||' rev='||revision||' pending='||coalesce(pending,'-')||
              ' last='||(SELECT max(number) FROM revisions r WHERE r.worktree_id=k.worktree_id)||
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
    let before = rows("restarted, waits");
    assert!(before[0].contains("pending=queued"), "{before:?}");
    fs::write(peer.join("src.mjs"), format!("{src}// saved\n")).unwrap();
    wait(|| {
        let r = h.repo.read(|tx| {
            tx.query_row("SELECT max(number) FROM revisions WHERE worktree_id=?", [id(&peer)], |r| r.get::<_, i64>(0))
        });
        !before[0].contains(&format!("last={r} ")) && current(&other, "y.test.mjs")
    });
    std::thread::sleep(Duration::from_secs(2));
    rows("after a save of src.mjs");
    fs::write(up.join("go"), "").unwrap();
    wait(|| current(&other, "x.test.mjs"));
    rows("x is current here");
    let mut after = vec![];
    for _ in 0..30 {
        after = rows("later");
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
