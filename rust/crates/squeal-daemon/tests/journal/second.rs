//! 032-904: a failure of a run that somebody asked for is not looked at again.
use super::*;
use rusqlite::OptionalExtension;
use squeal_store::repos::TestFileRef;
use std::fs;

#[test]
#[ignore = "requires paired Node executables"]
fn a_new_failure_of_a_forced_run_stands() {
    let repo = Repo::live("", true);
    let dir = repo.root.parent().unwrap();
    let red = dir.join("red");
    let test = format!(
        "import test from 'node:test';import {{existsSync}} from 'node:fs';
         test('works',()=>{{if(existsSync({red:?}))throw Error('red')}});"
    );
    fs::write(repo.root.join("x.test.mjs"), test).unwrap();
    let runs =
        || -> i64 { repo.read(|tx| tx.query_row("SELECT count(*) FROM runs", [], |r| r.get(0))) };
    let mut j = repo.start("alpha");
    drive(&mut j, |j| runs() == 1 && !j.engine().control().running);
    fs::write(&red, "").unwrap();
    let x = TestFileRef::new("app", "x.test.mjs");
    j.engine_mut().request_forced(&[x], u64::MAX).unwrap();
    let steps = std::cell::Cell::new(0);
    drive(&mut j, |j| {
        steps.set(steps.get() + usize::from(runs() > 1 && !j.engine().control().running));
        steps.get() > 150
    });
    assert_eq!(runs(), 2);
    let known = j.engine().status().files.remove(0).known.unwrap();
    let failed =
        |s: &squeal_engine::outcomes::State| s.outcome == squeal_engine::outcomes::Outcome::Fail;
    assert!(known.states.iter().any(failed));
    let key = format!("reruns:{}", j.engine().worktree());
    let row: Option<String> = repo.read(|tx| {
        tx.query_row("SELECT value FROM meta WHERE key=?", [&key], |r| r.get(0))
            .optional()
    });
    assert_eq!(row, None);
    j.retire().unwrap();
}
