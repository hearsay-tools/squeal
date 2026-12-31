use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use rusqlite::Connection;
use squeal_store::layout::worktree_id_for;

pub fn waiting(db: &Connection, root: &Path, common: &Path) {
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
        "INSERT INTO main.test_file_keys VALUES (?1, '', 'test/a.ts', 'key', 1, 'queued')",
        [&id],
    )
    .unwrap();
    db.execute(
        r#"INSERT INTO meta VALUES (?1, '{"kind":"waiting","for":"slot"}')"#,
        [format!("slow-tier:{id}")],
    )
    .unwrap();
}

pub fn config(base: &Path, scope: &str) {
    fs::create_dir_all(base.join("squeal")).unwrap();
    fs::write(
        base.join("squeal/config.json"),
        format!(r#"{{"capacity":{{"groupSlotScope":"{scope}"}}}}"#),
    )
    .unwrap();
}

pub fn hold(dir: &Path, name: &str, pid: u32) -> Connection {
    fs::create_dir_all(dir).unwrap();
    fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).unwrap();
    let lock = Connection::open(dir.join("slow.lock")).unwrap();
    lock.execute_batch(
        "PRAGMA locking_mode=EXCLUSIVE; CREATE TABLE holder(pid, worktree_id, since);",
    )
    .unwrap();
    lock.execute("INSERT INTO holder VALUES (?1, ?2, 1)", (pid, name))
        .unwrap();
    lock
}
