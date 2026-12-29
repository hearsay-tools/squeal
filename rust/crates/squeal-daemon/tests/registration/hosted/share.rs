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
    assert_eq!(starts.lines().count(), 12, "{starts}");
    assert_eq!(
        starts
            .lines()
            .collect::<std::collections::HashSet<_>>()
            .len(),
        12
    );
}
