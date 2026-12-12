//! Two worktrees of one clone, both waiting on a slot, served by one process (032-33).

use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use rusqlite::Connection;
use squeal_status::{ImportsDetail, Request, status_json};
use squeal_store::layout::{StorePaths, worktree_id_for};

fn waiting(db: &Connection, root: &Path, common: &Path) {
    let id = worktree_id_for(root).unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"slow":{"include":["test/*.ts"]}}"#,
    )
    .unwrap();
    db.execute(
        "INSERT INTO worktrees VALUES (?1, ?2, ?3, 0, 0, 'socket', 0, 100, 5, 'v')",
        (&id, root.to_str().unwrap(), common.to_str().unwrap()),
    )
    .unwrap();
    db.execute(
        "INSERT INTO test_file_keys VALUES (?1, '', 'test/a.ts', 'key', 1, 'queued')",
        [&id],
    )
    .unwrap();
    db.execute(
        r#"INSERT INTO meta VALUES (?1, '{"kind":"waiting","for":"slot"}')"#,
        [format!("slow-tier:{id}")],
    )
    .unwrap();
}

fn config(base: &Path, scope: &str) {
    fs::create_dir_all(base.join("squeal")).unwrap();
    fs::write(
        base.join("squeal/config.json"),
        format!(r#"{{"capacity":{{"groupSlotScope":"{scope}"}}}}"#),
    )
    .unwrap();
}

fn hold(dir: &Path, name: &str) -> Connection {
    fs::create_dir_all(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    let lock = Connection::open(dir.join("slow.lock")).unwrap();
    lock.execute_batch(
        "PRAGMA locking_mode=EXCLUSIVE; CREATE TABLE holder(pid, worktree_id, since);",
    )
    .unwrap();
    lock.execute("INSERT INTO holder VALUES (2147480002, ?1, 1)", [name])
        .unwrap();
    lock
}

#[test]
fn alternating_status_requests_see_only_their_own_slot() {
    let dir = std::env::temp_dir().join(format!("squeal-status-slots-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let dir = dir.canonicalize().unwrap();
    let a = dir.join("a");
    let b = dir.join("b");
    let common = a.join(".git");
    let git = common.join("worktrees/b");
    fs::create_dir_all(&git).unwrap();
    fs::create_dir(&b).unwrap();
    fs::write(b.join(".git"), format!("gitdir: {}", git.display())).unwrap();
    fs::write(git.join("commondir"), "../..").unwrap();
    let paths = StorePaths::of(&common);
    fs::create_dir_all(&paths.dir).unwrap();
    fs::write(paths.dir.join("repository-id"), "repo").unwrap();
    let db = Connection::open(paths.store).unwrap();
    let schema = include_str!("../../../../test/contracts/store/schema.sql");
    db.execute_batch(schema.split_once("-- database: code.sqlite").unwrap().0)
        .unwrap();
    waiting(&db, &a, &common);
    waiting(&db, &b, &common);
    drop(db);

    config(&a.join("config"), "user");
    config(&a.join("fallback/.config"), "user");
    config(&b.join("config"), "repository");
    config(&b.join("home/.config"), "user");
    let key = &squeal_keys::digest::sha256_hex(&[b"repo"])[..16];
    let user = hold(&a.join("run/squeal"), "a-user");
    let repo = hold(&b.join(format!("run/squeal/repo.{key}")), "b-repo");
    let home = hold(&b.join("run/squeal"), "b-user");
    for (root, xdg, home_set, expected) in [
        (&a, true, true, "a-user"),
        (&b, true, true, "b-repo"),
        (&a, false, false, "a-user"),
        (&b, false, true, "b-user"),
        (&a, true, true, "a-user"),
    ] {
        let env = |name: &str| {
            let path = match name {
                "HOME" if home_set => "home",
                "XDG_CONFIG_HOME" if xdg => "config",
                "XDG_RUNTIME_DIR" => "run",
                _ => return None,
            };
            Some(root.join(path).to_string_lossy().into_owned())
        };
        let request = Request {
            cwd: root,
            now: 100.0,
            wall_ms: 100.0,
            env: &env,
            uid: dir.metadata().unwrap().uid(),
            home_dir: &|| {
                assert!(!home_set);
                root.join("fallback").to_string_lossy().into_owned()
            },
            version: "v",
        };
        let (json, available) = status_json(&request, ImportsDetail::Newest);
        assert!(available, "{json:?}");
        let holders = json["slowSlot"]["holders"]
            .as_array()
            .expect("waiting on a slot");
        assert_eq!(holders.len(), 1, "{expected}: {holders:?}");
        assert_eq!(holders[0]["worktreeId"], expected);
    }
    drop((user, repo, home));
    fs::remove_dir_all(dir).unwrap();
}
