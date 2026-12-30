//! 032-1233: a restart leaves a queue, a save elsewhere lists it again with the
//! same key, then another worktree brings the result. That ends the queue.
use super::*;
use crate::engine::wait;

const X: &str = "import test from 'node:test';
import {appendFileSync,existsSync} from 'node:fs';
import {setTimeout} from 'node:timers/promises';
import {dep} from './dep.mjs';
test('x',async()=>{
 appendFileSync('../starts',import.meta.dirname.split('/').pop()+dep+'\\n');
 while (!existsSync('../go')) await setTimeout(50);
});";

#[test]
#[ignore = "requires paired Node executables"]
fn a_peers_result_ends_a_queue_that_a_save_listed_again() {
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["*.test.mjs"]}}],
        "coverage":{{"enabled":false}},"lint":{{"enabled":false}}}}"#
    );
    let put = |root: &Path, file: &str, text: &str| fs::write(root.join(file), text).unwrap();
    put(&repo.root, "squeal.config.json", &config);
    put(&repo.root, "dep.mjs", "export const dep = 1;\n");
    put(&repo.root, "src.mjs", "export const y = 1;\n");
    put(&repo.root, "x.test.mjs", X);
    // Only `y` reads what is saved: an edit of many tests withdraws all.
    for n in ["y", "z0", "z1", "z2"] {
        let read = if n == "y" { "import './src.mjs';" } else { "" };
        let text = format!("import test from 'node:test';{read}test('{n}',()=>{{}});\n");
        put(&repo.root, &format!("{n}.test.mjs"), &text);
    }
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "files"]);
    let peer = repo.linked();
    let up = peer.parent().unwrap().to_owned();
    for root in [&repo.root, &peer] {
        fs::create_dir(root.join("node_modules")).unwrap();
    }
    let h = Hosted::new(repo, "saved", 4);
    let current = |handle: &Handle, path: &str| {
        let files = handle.status(true, end()).unwrap().detail.unwrap().files;
        files.iter().any(|f| f.current && f.file.path == path)
    };
    let started = |line: &str| {
        let starts = fs::read_to_string(up.join("starts")).unwrap_or_default();
        starts.lines().any(|l| l == line)
    };
    // (own revision, last one, or 0 before a save, pending) of `x` in the peer.
    let x = || {
        h.repo.read(|tx| {
            tx.query_row(
                "SELECT revision,coalesce((SELECT max(number) FROM revisions r
                    WHERE r.worktree_id=k.worktree_id),0),pending
                 FROM test_file_keys k WHERE worktree_id=? AND path='x.test.mjs'",
                [id(&peer)],
                |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, Option<String>>(2)?,
                    ))
                },
            )
        })
    };
    let queued = || x().2.as_deref() == Some("queued");
    let waits = || {
        let sql = "SELECT value FROM meta WHERE key=?";
        let key = format!("claim-wait:{}", id(&peer));
        let value = (h.repo).read(|tx| tx.query_row(sql, [key], |r| r.get(0)).optional());
        value == Some(format!("1:{}", id(&h.repo.root)))
    };
    // `x` has run once, so its next key is known before its next run.
    fs::write(up.join("go"), "").unwrap();
    let owner = h.start(&h.repo.root).unwrap();
    wait(|| current(&owner, "x.test.mjs"));
    fs::remove_file(up.join("go")).unwrap();
    for root in [&h.repo.root, &peer] {
        put(root, "dep.mjs", "export const dep = 2;\n");
    }
    wait(|| started("repo2"));
    let other = h.start(&peer).unwrap();
    wait(waits);
    assert!(!retire(&other).failed);
    let other = h.start(&peer).unwrap();
    wait(|| current(&other, "y.test.mjs") && waits() && queued());
    let before = x().1;
    put(&peer, "src.mjs", "export const y = 1; // saved\n");
    wait(|| x().1 > before && current(&other, "y.test.mjs"));
    let (own, last, _) = x();
    assert!(queued(), "it still waits");
    fs::write(up.join("go"), "").unwrap();
    wait(|| current(&other, "x.test.mjs"));
    let until = Instant::now() + Duration::from_secs(10);
    while x().2.is_some() && Instant::now() < until {
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(x().2, None, "its row had revision {own} of {last}");
    assert!(!started(&format!(
        "{}2",
        peer.file_name().unwrap().to_str().unwrap()
    )));
    assert!(!retire(&other).failed);
    assert!(!retire(&owner).failed);
    assert_eq!(h.finish(), Health::Ended);
}
