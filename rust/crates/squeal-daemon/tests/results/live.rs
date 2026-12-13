use super::{fixture::*, schema};
use rusqlite::{Connection, OpenFlags, params};
use squeal_daemon::{results, scratch::Scratch};
use squeal_engine::assembly::{Registration, Seed, WorktreeEngine, Write};
use squeal_store::StoreKind;
use squeal_worktree::WorktreeEnv;
use std::{
    fs,
    os::unix::fs::DirBuilderExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

fn open(scratch: &Scratch) -> Connection {
    Connection::open_with_flags(
        scratch.database(StoreKind::Main).unwrap(),
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .unwrap()
}

fn ordinary(scratch: &Scratch, wt: &str, old: &str, expected: &str) {
    let mut child = Command::new(std::env::var_os("SQUEAL_NODE").unwrap())
        .env_clear()
        .arg(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/results/read.mjs"
        ))
        .arg(scratch.database(StoreKind::Main).unwrap())
        .args([wt, old, expected])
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

fn start(base: &Path, db: &mut Connection, id: &str) -> WorktreeEngine {
    let root = base.join("repo");
    let tmp = base.join(id);
    fs::DirBuilder::new().mode(0o700).create(&tmp).unwrap();
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let wt = squeal_keys::files::worktree_id(root.to_str().unwrap());
    let env = WorktreeEnv::new(
        root,
        tmp,
        base.into(),
        "/usr/bin/git".into(),
        Some(node.clone()),
        [(
            "PATH".into(),
            squeal_worktree::path_first(&node, None).unwrap(),
        )]
        .into(),
    )
    .unwrap();
    let reg = Registration::new(
        env,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
        id.into(),
    );
    WorktreeEngine::start(
        reg,
        Seed {
            known: history(db, &wt),
            ..Seed::default()
        },
        0,
    )
    .unwrap()
}

// 61-63 are not dependencies. Install the actual engine's pending key in
// the frozen schema. Stop after inventory commit (before ack) at the cut.
fn drive(e: &mut WorktreeEngine, db: &mut Connection, cut: bool, allow_run: bool) {
    let start = Instant::now();
    loop {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "{:?}",
            e.status()
        );
        let now = start.elapsed().as_millis() as u64;
        let wake = e.step(now, 10_000 + now as i64).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        assert!(allow_run || !e.control().running);
        if let Some((token, write)) = e.pending() {
            match write {
                Write::Inventory(index) => {
                    let f = e.inventory_files().next().unwrap();
                    let key = index.get(e.ledger(), &f).unwrap();
                    assert!(key.unmade.is_empty());
                    let tx = db.transaction().unwrap();
                    tx.execute(
                        "INSERT OR REPLACE INTO test_file_keys VALUES (?,?,?,?,?,NULL)",
                        params![
                            e.worktree(),
                            f.project,
                            f.path,
                            key.key,
                            e.ledger().number()
                        ],
                    )
                    .unwrap();
                    results::reclassify(&tx, e.worktree(), &[]).unwrap();
                    tx.commit().unwrap();
                    if cut {
                        return;
                    }
                }
                Write::Revision(_) => {}
                Write::Results(_) => {
                    let pending = e.pending_run().unwrap();
                    let copy = results::capture(e).unwrap();
                    assert!(apply(db, &copy).is_empty());
                    let stored: (i64, String) = db
                        .query_row(
                            "SELECT started_at,log_dir FROM runs WHERE id=?",
                            [&pending.batch.run.run_id],
                            |r| Ok((r.get(0)?, r.get(1)?)),
                        )
                        .unwrap();
                    assert_eq!(stored.0, pending.started_at);
                    assert_eq!(Path::new(&stored.1), pending.log_dir);
                }
            }
            e.ack(token).unwrap();
        }
        if !cut && e.control().ready && (!allow_run || e.status().files[0].current) {
            return;
        }
        if wake > now {
            std::thread::sleep(Duration::from_millis((wake - now).min(5)));
        }
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn committed_b_before_run_is_stale_to_ts_and_restarted_engine() {
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let repo = base.join("repo");
    fs::DirBuilder::new().mode(0o700).create(&repo).unwrap();
    assert!(
        Command::new("/bin/sh")
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .current_dir(&repo)
            .args(["-ec", "umask 077; exec git init -q"])
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&repo).unwrap();
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    fs::write(
        repo.join("squeal.config.json"),
        format!(
            r#"{{"nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
        ),
    )
    .unwrap();
    let path = repo.join("x.test.mjs");
    fs::write(&path, "import test from 'node:test'; test('works',()=>{});").unwrap();
    let mut db = schema(open(&scratch));
    db.execute_batch("PRAGMA journal_mode=WAL").unwrap();
    let mut a = start(&base, &mut db, "own");
    assert!(results::capture(&a).is_err());
    drive(&mut a, &mut db, false, true);
    let wt = a.worktree().to_owned();
    let known = history(&mut db, &wt);
    let key = known[0].1.key.as_ref().unwrap();
    assert_eq!(a.status().files[0].known.as_ref(), Some(&known[0].1));
    a.shutdown().unwrap();
    let mut hit = start(&base, &mut db, "same");
    drive(&mut hit, &mut db, false, false);
    assert!(hit.status().files[0].current);
    hit.shutdown().unwrap();
    fs::write(
        path,
        "import test from 'node:test'; test('works',()=>{throw Error('new')});",
    )
    .unwrap();
    let mut b = start(&base, &mut db, "cut");
    drive(&mut b, &mut db, true, false);
    b.shutdown().unwrap();
    drop(db);
    ordinary(&scratch, &wt, key, "stale");
    let mut db = open(&scratch);
    let mut restored = start(&base, &mut db, "restored");
    drive(&mut restored, &mut db, false, false);
    let file = &restored.status().files[0];
    assert!(!file.current);
    assert_ne!(&file.key, key);
    assert_eq!(file.known.as_ref(), Some(&known[0].1));
    restored.shutdown().unwrap();
    inventory(&mut db, "w", Some("A"));
    run(&mut db, "w", "A", "fail", &[("z", "fail")]);
    drop(db);
    ordinary(&scratch, "w", "A", "current");
}
