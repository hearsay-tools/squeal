use super::fixture::*;
use squeal_daemon::{ledger, results};
use squeal_engine::assembly::Write;
use squeal_store::StoreKind;
use std::{
    fs,
    process::Command,
    time::{Duration, Instant},
};

fn reader(repo: &Repo, id: &str, expected: &str) {
    let mut child = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .env_clear()
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/journal/read.mjs"
        ))
        .arg(repo.scratch.database(StoreKind::Main).unwrap())
        .args([id, expected])
        .spawn()
        .unwrap();
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(8) {
        if let Some(status) = child.try_wait().unwrap() {
            assert!(status.success());
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    child.kill().unwrap();
    child.wait().unwrap();
    panic!("TS reader timed out");
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn broken_config_cannot_keep_a_pass_current_without_inventory() {
    let repo = Repo::live(PASS, true);
    let mut j = repo.start("owner");
    assert!(settle(&mut j).is_empty());
    let id = j.engine().worktree().to_owned();
    let known = j.engine().status().files.remove(0).known.unwrap();
    reader(&repo, &id, "current");
    fs::write(repo.root.join("x.test.mjs"), "throw Error('broken');").unwrap();
    fs::write(repo.root.join("squeal.config.json"), "{").unwrap();
    j.engine_mut().reconcile();
    drive(
        &mut j,
        |j| matches!(j.engine().pending(), Some((_, Write::Revision(s))) if s.number() == Some(1) && s.changes().len() == 2),
    );
    assert!(commit(&mut j).is_empty());
    assert_eq!(repo.read(|tx| ledger::load(tx, &id)).revision, 1);
    reader(&repo, &id, "unknown");
    assert_eq!(repo.read(|tx| results::load(tx, &id))[0].1, known);
    j.retire().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn listing_only_pass_revokes_without_ledger_movement() {
    let repo = Repo::live(PASS, true);
    fs::write(repo.root.join(".gitignore"), "node_modules/\nother/*\n").unwrap();
    let dir = repo.root.join("other");
    fs::create_dir(&dir).unwrap();
    // Seed a recorded directory reader; its ignored entries have no ledger rows.
    repo.fault_db()
        .execute(
            "INSERT INTO meta(key,value) VALUES ('observed.app',?)",
            [r#"{"x.test.mjs":["other/"]}"#],
        )
        .unwrap();
    let mut j = repo.start("owner");
    assert!(settle(&mut j).is_empty());
    let id = j.engine().worktree().to_owned();
    let original = j.engine().status().files.remove(0);
    let before = repo.read(|tx| ledger::load(tx, &id)).cursor;
    fs::write(dir.join("entry"), "new").unwrap();
    j.engine_mut().reconcile();
    j.engine_mut().step(1, 1000).unwrap();
    let (_, Write::Revision(stage)) = j.engine().pending().unwrap() else {
        panic!()
    };
    assert!(stage.number().is_none() && stage.touched().is_empty());
    assert!(commit(&mut j).is_empty());
    assert_eq!(repo.read(|tx| ledger::load(tx, &id)).cursor, before);
    reader(&repo, &id, "unknown");
    ready(&mut j);
    let file = j.engine().status().files.remove(0);
    assert_ne!(file.key, original.key);
    assert!(!file.current);
    assert_eq!(file.known, original.known);
    j.retire().unwrap();
}
