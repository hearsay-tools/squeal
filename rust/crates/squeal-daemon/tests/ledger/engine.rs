//! The real engine can acknowledge a quiet pass without republishing its
//! inventory. The first restart must still recognize a stopped ignored add.
use super::*;
use squeal_daemon::ledger::Cursor;
use squeal_engine::assembly::{Registration, Seed, WorktreeEngine, Write};
use squeal_worktree::{WorktreeEnv, path_first};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::Command,
    time::{Duration, Instant},
};

const LOCK: &str = "node_modules/.package-lock.json";
fn registration(root: &Path, temp: &Path, name: &str) -> Registration {
    let node = PathBuf::from(std::env::var_os("SQUEAL_NODE").unwrap());
    let env = WorktreeEnv::new(
        root.into(),
        temp.into(),
        root.parent().unwrap().into(),
        "/usr/bin/git".into(),
        Some(node.clone()),
        [("PATH".into(), path_first(&node, None).unwrap())].into(),
    )
    .unwrap();
    Registration::new(
        env,
        concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../plugins/claude-code/dist/cli/squeal.mjs"
        )
        .into(),
        name.into(),
    )
}

fn acknowledge(
    db: &mut Connection,
    engine: &mut WorktreeEngine,
    cursor: &mut Cursor,
) -> Result<()> {
    let (token, write) = engine.pending().unwrap();
    let (tx, next) = match write {
        Write::Revision(stage) => {
            let pass = Revision::capture(cursor, engine.worktree(), engine.ledger(), stage)?;
            let tx = db.transaction()?;
            let next = apply(&tx, &pass)?;
            (tx, next)
        }
        Write::Inventory(_) => {
            let inputs =
                Inventory::capture(cursor, engine.ledger(), engine.inventory_inputs().unwrap())?;
            let tx = db.transaction()?;
            let next = replace_exact(&tx, &inputs)?;
            (tx, next)
        }
        Write::Results(_) | Write::Kept(..) => panic!("no run before inventory acknowledgement"),
    };
    tx.commit()?;
    *cursor = next;
    engine.ack(token).unwrap();
    Ok(())
}

fn reach_inventory(db: &mut Connection, e: &mut WorktreeEngine, cursor: &mut Cursor) -> Result<()> {
    let start = Instant::now();
    while !e.control().ready {
        assert!(
            start.elapsed() < Duration::from_secs(12),
            "{:?}",
            e.status()
        );
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        if e.pending().is_some() {
            acknowledge(db, e, cursor)?;
        } else {
            std::thread::sleep(Duration::from_millis(4));
        }
    }
    Ok(())
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_quiet_passes_then_stopped_ignored_add_reaches_revision_one() -> Result<()> {
    let dir = tempfile::tempdir().unwrap();
    let base = dir.path().canonicalize().unwrap();
    let root = base.join("repo");
    let temp = base.join("tmp");
    for path in [&root, &temp] {
        fs::create_dir(path).unwrap();
        fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
    }
    fs::create_dir(root.join("node_modules")).unwrap();
    fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"coverage":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(
        root.join("a.test.mjs"),
        "import test from 'node:test';test('works',()=>{})",
    )
    .unwrap();
    let output = Command::new("/bin/sh")
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .current_dir(&root)
        .args([
            "-ec",
            "umask 077; git init -q; git add .;
             git -c user.name=test -c user.email=test@example.org commit -qm clean",
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    let mut db = database()?;
    let tx = db.transaction()?;
    let id = register(
        &tx,
        root.to_str().unwrap(),
        root.join(".git").to_str().unwrap(),
        true,
        123,
    )?;
    let mut cursor = load(&tx, &id)?.cursor;
    tx.commit()?;
    let mut e =
        WorktreeEngine::start(registration(&root, &temp, "first"), Seed::default(), 0).unwrap();
    reach_inventory(&mut db, &mut e, &mut cursor)?;
    let expected = load(&db.transaction()?, &id)?.exact.unwrap();
    assert!(expected.names.iter().any(|name| name == LOCK.as_bytes()));
    assert!(e.quiet().unwrap());
    // The second look comes after twice the time.
    for now in [30_000, 90_000] {
        let epoch = e.ledger().epoch();
        e.step(now, 1_000 + now as i64).unwrap();
        assert!(matches!(e.pending(), Some((_, Write::Revision(_)))));
        acknowledge(&mut db, &mut e, &mut cursor)?;
        assert!(e.ledger().epoch() > epoch);
        assert!(e.control().quiet && e.control().ready);
        assert_eq!(
            load(&db.transaction()?, &id)?.exact.as_ref(),
            Some(&expected)
        );
    }
    e.shutdown().unwrap();

    fs::write(root.join(LOCK), r#"{"lockfileVersion":3,"packages":{}}"#).unwrap();
    let mut snap = load(&db.transaction()?, &id)?;
    assert_eq!(snap.revision, 0);
    assert_eq!(snap.exact, Some(expected));
    let seed = Seed {
        revision: snap.revision,
        rows: snap.rows,
        exact: snap.exact,
        ..Seed::default()
    };
    let mut e = WorktreeEngine::start(registration(&root, &temp, "second"), seed, 0).unwrap();
    reach_inventory(&mut db, &mut e, &mut snap.cursor)?;
    assert_eq!(e.ledger().number(), 1);
    let changes: String =
        db.query_row("SELECT changes FROM revisions WHERE number=1", [], |r| {
            r.get(0)
        })?;
    let changes = squeal_json::parse(&changes).unwrap();
    assert_eq!(changes[0]["path"].as_str(), Some(LOCK));
    assert_eq!(changes[0]["ignored"].as_bool(), Some(true));
    e.shutdown().unwrap();
    Ok(())
}
