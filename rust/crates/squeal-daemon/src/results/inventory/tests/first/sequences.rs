//! Deterministic sequences over the real schema. Two connections commit
//! independently; a restart drops the writer's witness cache and connection.
use super::*;
use std::path::Path;

use crate::random::Random;

fn open(path: &Path) -> Connection {
    let db = Connection::open(path).unwrap();
    db.execute_batch("PRAGMA journal_mode=MEMORY; PRAGMA synchronous=OFF")
        .unwrap();
    db
}

fn reset(db: &mut Connection) {
    let tx = db.transaction().unwrap();
    tx.execute_batch(
        "DELETE FROM main.known_states; DELETE FROM checks; DELETE FROM main.test_file_keys;
        DELETE FROM results; DELETE FROM imports; DELETE FROM runs; DELETE FROM meta;
        DELETE FROM environments; DELETE FROM worktree_environment_hashes;
        INSERT INTO environments VALUES ('h','{\"project\":\"app\",\"runnerName\":\"node\"}',1);
        INSERT INTO worktree_environment_hashes VALUES ('root','app','h',1);",
    )
    .unwrap();
    seed(&tx);
    apply(&tx, &late("running.js")).unwrap();
    tx.commit().unwrap();
}

fn sequence(db: &mut Connection, other: &mut Connection, path: &Path, n: u64) {
    let mut r = Random::seeded(n);
    let mut trace = format!("seed {n}");
    reset(db);
    crate::inventory::witness::clear();
    for i in 0..(4 + r.below(5)) {
        let file = r.of(&["queued.js", "running.js", "unkeyed.js", "kept.js"]);
        let action = r.of(&[
            "edit", "all", "growth", "group", "claim", "queue", "remove", "rename", "restore",
            "pass", "inherit", "import", "cut", "restart", "damage", "lost key",
        ]);
        let foreign = r.below(2) == 1;
        trace.push_str(&format!("; {action} {file} foreign={foreign}"));
        if action == "restart" {
            crate::inventory::witness::clear();
            *db = open(path);
        }
        let tx = if foreign {
            other.transaction()
        } else {
            db.transaction()
        }
        .unwrap();
        let run = format!("run-{i}");
        let one = [TestFileRef::new("app", file)];
        let sql = |statement| tx.execute(statement, [ROOT, file]).unwrap();
        match action {
            "all" => {
                invalidate(&tx, ROOT, None).unwrap();
            }
            "edit" => {
                invalidate_files(&tx, ROOT, &one).unwrap();
            }
            "growth" => {
                Invalidation::new(&tx)
                    .unwrap()
                    .project(ROOT, "app")
                    .unwrap();
            }
            "group" => {
                tx.execute(
                    "UPDATE environments SET descriptor=json_set(descriptor,'$.runnerName',?)",
                    [&run],
                )
                .unwrap();
                sql(
                    "UPDATE OR REPLACE main.test_file_keys SET project='lib' WHERE worktree_id=? AND path=?",
                );
            }
            "claim" => {
                sql(
                    "UPDATE main.test_file_keys SET pending='running' WHERE worktree_id=? AND path=? AND key IS NOT NULL",
                );
            }
            "queue" => {
                sql(
                    "UPDATE main.test_file_keys SET pending='queued' WHERE worktree_id=? AND path=?",
                );
            }
            "lost key" => {
                sql("UPDATE main.test_file_keys SET key=NULL WHERE worktree_id=? AND path=?");
            }
            "damage" => {
                sql(
                    "UPDATE main.known_states SET validity='current',summary='changed' WHERE worktree_id=? AND check_id IN (SELECT id FROM checks WHERE test_path=?)",
                );
            }
            "remove" | "rename" => {
                sql("DELETE FROM main.test_file_keys WHERE worktree_id=? AND path=?");
                if action == "rename" {
                    tx.execute(
                        "INSERT INTO main.test_file_keys VALUES (?,'app',?,'other',5,NULL)",
                        [ROOT, &run],
                    )
                    .unwrap();
                }
                // The whole listing forgets the old name before the next edit.
                reclassify(&tx, ROOT, &one).unwrap();
            }
            "restore" => {
                tx.execute(
                    "INSERT OR REPLACE INTO main.test_file_keys VALUES (?,'app',?,?,6,NULL)",
                    [ROOT, file, r.of(&[K, "other"])],
                )
                .unwrap();
            }
            "pass" | "cut" => {
                sql("INSERT OR IGNORE INTO main.test_file_keys VALUES (?,'app',?,NULL,6,NULL)");
                if action == "cut" {
                    invalidate_files(&tx, ROOT, &one).unwrap();
                }
                apply(&tx, &late(file).with_run(&run)).unwrap();
            }
            "inherit" | "import" => inherit(&tx, action == "import", &run),
            "restart" => (),
            _ => unreachable!(),
        }
        tx.commit().unwrap();
        if i % 2 == 1 || action == "restart" {
            let tx = db.transaction().unwrap();
            compare(&tx, &trace);
            tx.commit().unwrap();
        }
    }
}

#[test]
#[ignore = "032-1110: 20,000 transaction sequences"]
fn every_first_inventory_agrees_with_a_whole_look() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("main.sqlite");
    let mut db = open(&path);
    let sql = include_str!("../../../../../../../../test/contracts/store/schema.sql");
    db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
        .unwrap();
    let mut other = open(&path);
    for n in 1..=20_000 {
        sequence(&mut db, &mut other, &path, n);
    }
}
