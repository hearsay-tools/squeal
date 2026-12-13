//! Exercise inventory through the real writer, including durable restart evidence.
#[path = "../journal/fixture.rs"]
#[allow(dead_code)]
mod fixture;
use fixture::{Repo, ready, settle};
use squeal_daemon::inventory::{load, stamp};
use squeal_engine::outcomes::Outcome;
use squeal_json::array;
use std::fs;

fn listing_repo() -> Repo {
    let repo = Repo::live(
        r#"import test from 'node:test';
        import {readdirSync} from 'node:fs';
        test('lists', () => { readdirSync('data', {recursive:true}); });"#,
        true,
    );
    // node:test reports module loads, not directory reads. Seed a peer's observation.
    repo.fault_db()
        .execute_batch(
            r#"INSERT INTO meta(key,value) VALUES
      ('observed.app','{"x.test.mjs":["data/"]}'),
      ('dev.inventory.recursive.app','{"x.test.mjs":["data/"]}'),
      ('dev.inventory.growth','1');"#,
        )
        .unwrap();
    fs::create_dir_all(repo.root.join("data/sub")).unwrap();
    fs::write(repo.root.join("data/sub/a"), "file").unwrap();
    repo
}

fn snapshot(repo: &Repo) -> (String, String, i64) {
    repo.read(|tx| {
        tx.query_row(
            "SELECT key,closure_paths,(SELECT count(*) FROM runs) FROM test_file_keys
         JOIN test_files USING(project,path) WHERE path='x.test.mjs'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    })
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn recursive_listing_survives_removal_and_restart_without_another_run() {
    let repo = listing_repo();
    let mut live = repo.start("live");
    assert!(settle(&mut live).is_empty());
    let first = snapshot(&repo);
    let shared = repo.read(load);
    let observed = shared.observed.unwrap();
    let row = &observed["observed"][0];
    assert_eq!(row["directories"], array!["data", "data/sub"]);
    assert_eq!(row["recursive"], array!["data"]);
    assert!(shared.globs.is_empty());
    assert_eq!(first.1, r#"["data/","data/sub/","x.test.mjs"]"#);
    fs::remove_file(repo.root.join("data/sub/a")).unwrap();
    fs::remove_dir(repo.root.join("data/sub")).unwrap();
    live.engine_mut().reconcile();
    assert!(settle(&mut live).is_empty());
    let removed = snapshot(&repo);
    assert_eq!(live.engine().control().revision, 1);
    assert_ne!(removed.0, first.0);
    assert_eq!(removed.1, first.1);
    assert_eq!(removed.2, first.2 + 1);
    let pass = live.engine().status().files.remove(0).known.unwrap();
    assert!(pass.states.iter().all(|s| s.outcome == Outcome::Pass));
    live.retire().unwrap();

    let mut restored = repo.start("restored");
    ready(&mut restored);
    assert_eq!(restored.engine().control().revision, 1);
    let hit = restored.engine().status().files.remove(0);
    assert_eq!(hit.key, removed.0);
    assert!(hit.current);
    assert_eq!(hit.known, Some(pass));
    restored.engine_mut().hold_until(None);
    assert!(settle(&mut restored).is_empty());
    assert_eq!(snapshot(&repo), removed);
    assert_eq!(repo.read(stamp), shared.stamp);
    restored.retire().unwrap();
}
