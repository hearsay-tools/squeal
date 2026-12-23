//! 003-52: what the daemon stores and answers while a runner cannot list.
use super::fixture::*;
use squeal_daemon::registration::Handle;
use squeal_json::{Value, parse};
use squeal_store::layout::worktree_id_of_real_path;
use std::{
    fs,
    path::Path,
    time::{Duration, Instant},
};

const PASS: &str = "import test from 'node:test';test('works',()=>{});";

/// A Vitest that needs `ms` to fail: its retries overlap the calls of a test.
fn broken(root: &Path, ms: u32) {
    let at = root.join("node_modules/vitest");
    fs::create_dir_all(&at).unwrap();
    fs::write(
        at.join("package.json"),
        r#"{"name":"vitest","version":"5.0.3","type":"module","exports":{"./package.json":"./package.json","./*":"./slow.mjs"}}"#,
    )
    .unwrap();
    let slow = format!("await new Promise(r=>setTimeout(r,{ms}));throw Error('half installed');");
    fs::write(at.join("slow.mjs"), slow).unwrap();
}
fn vite(root: &Path) {
    fs::write(
        root.join("vite.config.mjs"),
        "// vitest\nexport default {};",
    )
    .unwrap();
}
fn id(repo: &Repo) -> String {
    worktree_id_of_real_path(repo.root.to_str().unwrap())
}
fn row(repo: &Repo) -> Option<Value> {
    use rusqlite::OptionalExtension;
    let key = format!("failed-runners.{}", id(repo));
    let text: Option<String> = repo.read(|tx| {
        tx.query_row("SELECT value FROM meta WHERE key=?", [&key], |r| r.get(0))
            .optional()
    });
    text.map(|t| parse(&t).unwrap())
}
/// Project, path, key present, pending present.
fn keys(repo: &Repo) -> Vec<(String, bool)> {
    repo.read(|tx| {
        tx.prepare(
            "SELECT path,key IS NOT NULL OR pending IS NOT NULL FROM test_file_keys ORDER BY path",
        )?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
    })
}
fn current(h: &Handle) -> Vec<(String, bool)> {
    let files = h.status(true, end()).unwrap().detail.unwrap().files;
    files
        .into_iter()
        .map(|f| (f.file.path, f.current))
        .collect()
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_status_refresh_never_waits_for_the_retry_of_a_failed_runner() {
    let repo = Repo::live(PASS, true);
    vite(&repo.root);
    broken(&repo.root, 2_500);
    let h = owners(&repo).start(settings(&repo.root)).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.ready && o.failed_runners == 1 && !o.running)
            && current(&h) == [("x.test.mjs".into(), true)]
    });
    let stored = row(&repo).expect("the failed runner is on record");
    assert_eq!(stored["runners"][0]["runner"], "vitest");
    let reason = stored["runners"][0]["reason"].as_str().unwrap();
    assert!(reason.contains("half installed"), "{reason}");
    assert_eq!(stored["files"], 0);
    let mut during = 0;
    for _ in 0..12 {
        let start = Instant::now();
        let seen = h.refresh(false, end()).unwrap().observation;
        assert!(start.elapsed() < Duration::from_secs(2), "{seen:?}");
        assert!(seen.ready && seen.failed_runners == 1, "{seen:?}");
        during += usize::from(seen.retrying);
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(during > 0, "no refresh came during a retry");
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_refresh_ends_when_the_only_runner_fails() {
    let repo = Repo::live(PASS, true);
    vite(&repo.root);
    broken(&repo.root, 0);
    let config = r#"{"coverage":{"enabled":false}}"#;
    fs::write(repo.root.join("squeal.config.json"), config).unwrap();
    let h = owners(&repo).start(settings(&repo.root)).unwrap();
    for _ in 0..2 {
        let start = Instant::now();
        let seen = h.projected_refresh(false, end()).unwrap().observation;
        assert!(start.elapsed() < Duration::from_secs(12));
        assert!(!seen.ready && seen.problem, "{seen:?}");
        assert_eq!(seen.failed_runners, 1);
        assert_eq!(row(&repo).unwrap()["runners"][0]["runner"], "vitest");
    }
    // Never a proof, and never a wait to the caller's own deadline.
    let start = Instant::now();
    let refused = h.refresh(false, end()).unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::WouldBlock);
    assert!(start.elapsed() < Duration::from_secs(12));
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn files_of_a_runner_that_fails_later_lose_their_key_and_stay() {
    let repo = Repo::live(PASS, true);
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let policy = |other: &str| {
        format!(
            r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"nodeTest":[
            {{"name":"app","node":"{node}","include":["x.test.mjs"]}},
            {{"name":"other","node":"{other}","include":["y.test.mjs"]}}],
            "coverage":{{"enabled":false}}}}"#
        )
    };
    fs::write(repo.root.join("squeal.config.json"), policy(&node)).unwrap();
    fs::write(repo.root.join("y.test.mjs"), PASS).unwrap();
    let h = owners(&repo).start(settings(&repo.root)).unwrap();
    let both = [("x.test.mjs".into(), true), ("y.test.mjs".into(), true)];
    wait(|| h.last().is_ok_and(|o| o.ready) && current(&h) == both);
    assert_eq!(row(&repo), None);
    fs::write(
        repo.root.join("squeal.config.json"),
        policy("/nonexistent/node"),
    )
    .unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready && o.failed_runners == 1) && current(&h) == both[..1]);
    assert_eq!(keys(&repo), [both[0].clone(), ("y.test.mjs".into(), false)]);
    let stored = row(&repo).unwrap();
    assert_eq!(stored["files"], 1);
    assert_eq!(stored["projects"][0], "other");
    let stale: String = repo.read(|tx| {
        tx.query_row(
            "SELECT DISTINCT s.validity FROM known_states s JOIN checks c ON c.id=s.check_id
             WHERE c.test_path='y.test.mjs'",
            [],
            |r| r.get(0),
        )
    });
    assert_ne!(stale, "current");
    // Its recovery needs no restart, no run and leaves no record.
    fs::write(repo.root.join("squeal.config.json"), policy(&node)).unwrap();
    wait(|| {
        h.last().is_ok_and(|o| o.ready && o.failed_runners == 0)
            && current(&h) == both
            && row(&repo).is_none()
    });
    assert_eq!(keys(&repo), both);
    assert!(!h.retire(end()).unwrap().failed);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_recovery_without_an_edit_restores_the_key_and_clears_the_record() {
    let repo = Repo::live(PASS, true);
    let node = repo.root.join("node_modules/own-node");
    let own = std::env::var("SQUEAL_PEER_NODE").unwrap();
    fs::create_dir_all(node.parent().unwrap()).unwrap();
    let policy = format!(
        r#"{{"baseline":{{"onStart":"lookup-then-run-missing"}},"nodeTest":[
        {{"name":"app","node":"{own}","include":["x.test.mjs"]}},
        {{"name":"other","node":"{}","include":["y.test.mjs"]}}],
        "coverage":{{"enabled":false}}}}"#,
        node.display()
    );
    fs::write(repo.root.join("squeal.config.json"), policy).unwrap();
    fs::write(repo.root.join("y.test.mjs"), PASS).unwrap();
    std::os::unix::fs::symlink(&own, &node).unwrap();
    let both = [("x.test.mjs".into(), true), ("y.test.mjs".into(), true)];
    let pool = owners(&repo);
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready) && current(&h) == both);
    assert!(!h.retire(end()).unwrap().failed);
    fs::remove_file(&node).unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| h.last().is_ok_and(|o| o.ready && o.failed_runners == 1) && row(&repo).is_some());
    assert_eq!(keys(&repo), [both[0].clone(), ("y.test.mjs".into(), false)]);
    let revision = h.last().unwrap().revision;
    std::os::unix::fs::symlink(own, node).unwrap();
    // y keeps its result, so no run follows that would publish it again.
    // Git and the watcher see nothing. A quiet owner tries again when asked.
    wait(|| {
        let _ = h.refresh(false, end());
        h.last().is_ok_and(|o| o.ready && o.failed_runners == 0)
            && row(&repo).is_none()
            && current(&h) == both
    });
    assert_eq!(h.last().unwrap().revision, revision);
    assert!(!h.retire(end()).unwrap().failed);
}

/// 032-546: every hook started an engine that failed the same way, and status
/// said for ever that the files are still being listed.
#[test]
#[ignore = "requires paired Node executables"]
fn an_engine_that_stops_says_why_until_one_lists() {
    let repo = Repo::live(PASS, true);
    let pool = owners(&repo);
    let listed = |h: &Handle| h.last().is_ok_and(|o| o.ready) && current(h).len() == 1;
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| listed(&h));
    h.retire(end()).unwrap();
    let before = keys(&repo);
    let db = repo.fault_db();
    db.execute("INSERT INTO meta VALUES ('observed.damaged','{')", [])
        .unwrap();
    for _ in 0..2 {
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| {
            h.last()
                .is_err_and(|e| e.kind() != std::io::ErrorKind::WouldBlock)
        });
        assert!(h.retire(end()).unwrap().failed);
        let stored = row(&repo).expect("the error is on record");
        assert_eq!(stored["runners"][0]["runner"], "*");
        let reason = stored["runners"][0]["reason"].as_str().unwrap();
        assert!(
            reason.starts_with("Squeal's engine stopped with an error: "),
            "{reason}"
        );
        // It says nothing about the files.
        assert_eq!(keys(&repo), before);
    }
    db.execute("DELETE FROM meta WHERE key='observed.damaged'", [])
        .unwrap();
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| listed(&h));
    assert_eq!(row(&repo), None);
    h.retire(end()).unwrap();
}
