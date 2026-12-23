//! 032-530. A test that leaves a new directory where it reads moves its own
//! key on every run. No edit does, so its refusals count across keys.
use crate::engine::journal::{Repo, drive, ready};
use squeal_daemon::journal::{Journal, Progress};
use squeal_scheduler::Phase;
use squeal_store::{StoreKind, repos::TestFileRef};
use std::{
    fs,
    time::{Duration, Instant},
};

const LEAVES: &str = r"import test from 'node:test';
import {mkdtempSync, readdirSync} from 'node:fs';
test('lists', () => { readdirSync('data', {recursive:true}); mkdtempSync('data/empty/'); });";

fn repo() -> Repo {
    let repo = Repo::live(LEAVES, true);
    // node:test reports no directory reads. Seed a peer's observation.
    repo.fault_db()
        .execute_batch(
            r#"INSERT INTO meta(key,value) VALUES
      ('observed.app','{"x.test.mjs":["data/"]}'),
      ('dev.inventory.recursive.app','{"x.test.mjs":["data/"]}'),
      ('dev.inventory.growth','1');"#,
        )
        .unwrap();
    fs::create_dir_all(repo.root.join("data/empty")).unwrap();
    repo
}

fn made(repo: &Repo) -> usize {
    fs::read_dir(repo.root.join("data/empty")).unwrap().count()
}

/// Each run leaves one directory, so they count the runs.
fn given_up(repo: &Repo, j: &mut Journal, runs: usize) {
    let done = |j: &Journal| {
        let status = j.engine().status();
        status.ready && !status.running && status.files[0].phase == Some(Phase::Unknown)
    };
    drive(j, done);
    let end = Instant::now() + Duration::from_millis(500);
    drive(j, |j| {
        assert!(done(j) && !j.engine().status().files[0].current);
        Instant::now() > end
    });
    while !matches!(j.poll(1000).unwrap(), Progress::Idle) {}
    assert_eq!(made(repo), runs);
}

fn file() -> TestFileRef {
    TestFileRef::new("app", "x.test.mjs")
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_test_that_moves_its_own_key_is_given_up_with_no_result() {
    let repo = repo();
    let mut live = repo.start("live");
    given_up(&repo, &mut live, 4);
    let status = squeal_status::scratch::status(
        &squeal_status::Request {
            cwd: &repo.root,
            now: 2000.,
            wall_ms: 2000.,
            env: &|_| None,
            home_dir: &String::new,
            pinned_node: &|_| Err(std::io::ErrorKind::Unsupported.into()),
            uid: rustix::process::getuid().as_raw(),
            version: "0.0.0",
        },
        |kind: StoreKind| repo.scratch.database(kind),
        2000,
        None,
    )
    .unwrap()
    .0;
    let unknown = &status["unknownTestFiles"];
    assert_eq!(unknown["total"].as_i64(), Some(1));
    // The store keeps no record of a refused run, so this is all it can say.
    assert_eq!(
        unknown["files"][0]["reason"].as_str(),
        Some("never run at this key, and nothing queued it")
    );
    for (_, count) in status["breakdown"]["currentByOutcome"]
        .as_object()
        .unwrap()
        .iter()
    {
        assert_eq!(count.as_i64(), Some(0));
    }
    live.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn a_given_up_test_runs_again_when_asked_edited_or_restarted() {
    let repo = repo();
    let mut live = repo.start("live");
    given_up(&repo, &mut live, 4);
    live.engine_mut().request(&[file()], 100_000).unwrap();
    given_up(&repo, &mut live, 8);
    // Somebody else, while nothing runs. An extra round, not a missed run.
    fs::create_dir(repo.root.join("data/other")).unwrap();
    live.engine_mut().reconcile();
    given_up(&repo, &mut live, 12);
    live.retire().unwrap();
    let mut restored = repo.start("restored");
    given_up(&repo, &mut restored, 16);
    fs::write(
        repo.root.join("x.test.mjs"),
        LEAVES.replace("mkdtempSync('data/empty/')", ""),
    )
    .unwrap();
    restored.engine_mut().reconcile();
    drive(&mut restored, |j| {
        j.engine().control().ready && j.engine().status().files[0].current
    });
    assert_eq!(made(&repo), 16);
    // An accepted run ends the count. Each of these is somebody else's.
    for n in 0..6 {
        let key = restored.engine().status().files.remove(0).key;
        fs::create_dir(repo.root.join(format!("data/later{n}"))).unwrap();
        restored.engine_mut().reconcile();
        drive(&mut restored, |j| {
            let file = j.engine().status().files.remove(0);
            j.engine().control().ready && file.current && file.key != key
        });
    }
    restored.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn an_edit_in_another_worktree_does_not_run_a_given_up_test_again() {
    let repo = repo();
    let peer = repo.linked();
    fs::create_dir_all(peer.join("data/empty")).unwrap();
    let mut live = repo.start("live");
    given_up(&repo, &mut live, 4);
    let mut other = repo.at(&peer, "linked");
    ready(&mut other);
    fs::write(peer.join("x.test.mjs"), "import 'node:test';").unwrap();
    other.engine_mut().reconcile();
    ready(&mut other);
    assert_eq!(other.engine().control().revision, 1);
    live.engine_mut().reconcile();
    given_up(&repo, &mut live, 4);
    other.retire().unwrap();
    live.retire().unwrap();
}
