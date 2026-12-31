//! 032-1130: a durable queue entry can outlive a session even when this
//! worktree already knows a result at the key. A lookup cannot pay that debt.
use super::*;
use crate::engine::wait;
use std::process::Command;

#[path = "../../../../squeal-engine/tests/assembly/python.rs"]
#[allow(dead_code)]
mod python;

struct Scratch(PathBuf);
impl Scratch {
    fn write(&self, file: &str, body: &str) {
        fs::write(self.0.join("repo").join(file), body).unwrap();
    }
}

#[test]
#[ignore = "requires Python and the hosted runtime"]
fn pytest_runs_again_at_its_own_known_key() {
    let repo = Store::live();
    let fixture = Scratch(repo.root.parent().unwrap().into());
    python::python(&fixture);
    fixture.write("test_sample.py", "def test_sample():\n    assert True\n");
    owed(repo, true);
}

#[test]
#[ignore = "requires paired Node executables"]
fn node_clears_the_queue_at_its_own_known_key() {
    let repo = Store::live();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let fixture = Scratch(repo.root.parent().unwrap().into());
    fixture.write(
        "squeal.config.json",
        &format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["*.test.mjs"]}}],
        "coverage":{{"enabled":false}}}}"#
        ),
    );
    fixture.write(
        "a.test.mjs",
        "import test from 'node:test';test('works',()=>{})",
    );
    fs::create_dir(repo.root.join("node_modules")).unwrap();
    owed(repo, false);
}

#[test]
#[ignore = "requires paired Node executables"]
fn vitest_clears_the_queue_at_its_own_known_key() {
    let repo = Store::live();
    let fixture = Scratch(repo.root.parent().unwrap().into());
    fixture.write(".gitignore", "node_modules/\n");
    fixture.write("package.json", r#"{"type":"module"}"#);
    fixture.write(
        "squeal.config.json",
        r#"{"baseline":{"onStart":"lookup-then-run-missing"},
        "coverage":{"enabled":false},"lint":{"enabled":false}}"#,
    );
    fixture.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['*.test.mjs']}};",
    );
    fixture.write(
        "a.test.mjs",
        "import {test} from 'vitest';test('works',()=>{})",
    );
    fs::create_dir(repo.root.join("node_modules")).unwrap();
    let vitest = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/vitest");
    std::os::unix::fs::symlink(
        vitest.canonicalize().unwrap(),
        repo.root.join("node_modules/vitest"),
    )
    .unwrap();
    owed(repo, false);
}

// Python needs proof of the local interpreter again. With no local selection
// the existing Node and Vitest results are hits, so the debt clears at once.
fn owed(repo: Store, needs_run: bool) {
    crate::common::git(&repo.root, &["add", "."]);
    crate::common::git(&repo.root, &["commit", "-qm", "sample"]);
    let h = Hosted::new(repo, "owed", 4);
    let run = |handle: &Handle| {
        let files = handle.status(true, end()).unwrap().detail.unwrap().files;
        let file = files.first().filter(|f| f.current)?;
        Some(file.known.as_ref()?.run.run_id.clone())
    };
    let first = h.start(&h.repo.root).unwrap();
    wait(|| run(&first).is_some());
    let old = run(&first).unwrap();
    assert!(!retire(&first).failed);
    drop(first);
    let changed = h
        .repo
        .fault_db()
        .execute(
            "UPDATE main.test_file_keys SET pending='queued' WHERE worktree_id=? AND key IS NOT NULL",
            [id(&h.repo.root)],
        )
        .unwrap();
    assert_eq!(changed, 1);
    let next = h.start(&h.repo.root).unwrap();
    wait(|| {
        run(&next).is_some()
            && h.repo.read(|tx| {
                tx.query_row(
        "SELECT pending IS NULL FROM test_file_keys WHERE worktree_id=? AND key IS NOT NULL",
        [id(&h.repo.root)], |r| r.get::<_,bool>(0))
            })
    });
    assert_eq!(run(&next).unwrap() != old, needs_run);
    assert!(!retire(&next).failed);
    drop(next);
    assert_eq!(h.finish(), Health::Ended);
}
