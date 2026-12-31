//! 032-1205. A row whose revision alone moved is written without its key, and
//! that leaves what the whole write of the row left.
use super::*;
use rusqlite::types::Value as Sql;

/// Refuses the short write of each row once, so that the whole one follows.
const LONG: &str = "CREATE TEMP TABLE refused(id,path);
    CREATE TEMP TRIGGER long BEFORE UPDATE ON main.test_file_keys
    WHEN NEW.key IS OLD.key AND NEW.pending IS OLD.pending AND NEW.revision<>OLD.revision
      AND NOT EXISTS (SELECT 1 FROM refused WHERE id=NEW.worktree_id AND path=NEW.path)
    BEGIN INSERT INTO refused VALUES(NEW.worktree_id,NEW.path); SELECT RAISE(IGNORE); END;";

struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).unwrap()
    }
}

fn all(db: &Connection, sql: &str) -> Vec<Vec<Sql>> {
    let mut query = db.prepare(sql).unwrap();
    let n = query.column_count();
    let rows = query.query_map([], |r| (0..n).map(|i| r.get(i)).collect());
    rows.unwrap().collect::<Result<_>>().unwrap()
}

type Entry = (Option<usize>, Option<&'static str>);

fn inventory(name: &str, tree: &BTreeMap<usize, Entry>, revision: i64) -> Inventory {
    let mut inv = listing(name, 0);
    inv.revision = revision;
    inv.at = revision;
    for (&i, &(key, pending)) in tree {
        let mut row = listing(name, i + 1).files.remove(&file(i)).unwrap();
        row.key = key.map(|k| format!("f{i}c{k}"));
        row.pending = pending;
        inv.files.insert(file(i), row);
    }
    inv
}

#[test]
fn a_random_series_leaves_the_same_rows_the_long_way() {
    let mut short = 0;
    for seed in 1..=24_u64 {
        let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut stores = [Store::new(), Store::new()];
        for store in &stores {
            crate_hide(&store.db);
        }
        stores[0].db.execute_batch(LONG).unwrap();
        let start: BTreeMap<usize, Entry> = (0..10).map(|i| (i, (Some(0), None))).collect();
        let mut trees = [("a", start.clone(), 1_i64), ("b", start, 1)];
        let mut old = trees.clone();
        for step in 0..120 {
            let who = dice.roll(2);
            let (i, content) = (dice.roll(12), dice.roll(4));
            let event = dice.roll(12);
            let (name, tree, revision) = &mut trees[who];
            let mut sql = None;
            match event {
                0..=2 => {
                    old[who].1 = tree.clone();
                    let key = (content != 3).then_some(content);
                    tree.insert(i, (key, [None, Some("queued"), Some("running")][dice.roll(3)]));
                }
                3 => drop(tree.remove(&i)),
                // A branch switch and back.
                4 => std::mem::swap(tree, &mut old[who].1),
                // Many files begin to wait, or their results arrive.
                5 => tree.values_mut().for_each(|e| e.1 = Some("queued")),
                6 => tree.values_mut().for_each(|e| e.1 = None),
                // Another process moves, takes or removes a row; or no key is proven.
                7 => sql = Some(format!("UPDATE main.test_file_keys SET key='peer' WHERE path='t{i}'")),
                8 => sql = Some(format!("UPDATE main.test_file_keys SET pending='running' WHERE path='t{i}'")),
                9 => sql = Some(format!("DELETE FROM main.test_file_keys WHERE path='t{i}'")),
                10 => sql = Some(format!("INSERT OR IGNORE INTO main.meta VALUES('dev.withdrawn.{name}','1')")),
                _ => (),
            }
            *revision += i64::from(dice.roll(4) != 0);
            let mut inv = inventory(name, tree, *revision);
            inv.partial = dice.roll(6) == 0;
            inv.tentative = !inv.partial && dice.roll(8) == 0;
            if inv.partial {
                inv.files.retain(|f, _| f.path.len() == 2 && f.path.as_str() > "t4");
            }
            // A new process: nothing is remembered, and the connection is another one.
            let restart = dice.roll(10) == 0;
            let label = format!("seed {seed} step {step} event {event} of {}", inv.worktree);
            let mut said = vec![];
            for (n, store) in stores.iter_mut().enumerate() {
                forget();
                own::clear();
                if restart {
                    let path: String = store.db.path().unwrap().into();
                    store.db = Connection::open(path).unwrap();
                    crate_hide(&store.db);
                    if n == 0 {
                        store.db.execute_batch(LONG).unwrap();
                    }
                }
                if let Some(sql) = &sql {
                    store.other.execute_batch(sql).unwrap();
                }
                if n == 0 {
                    store.db.execute_batch("DELETE FROM temp.refused").unwrap();
                }
                let marker = "SELECT value FROM main.meta WHERE key LIKE 'states-marker.%' ORDER BY key";
                let before = all(&store.db, marker);
                let tx = store.db.transaction().unwrap();
                let (removed, dirty) = inv.replace_tracked(&tx).unwrap();
                results::reclassify_files(&tx, &inv.worktree, &removed, &dirty).unwrap();
                inv.sweep_all(&tx).unwrap();
                tx.commit().unwrap();
                let moved = before != all(&store.db, marker);
                if n == 0 {
                    short += all(&store.db, "SELECT * FROM temp.refused").len();
                }
                let rows = all(&store.db, "SELECT * FROM main.test_file_keys ORDER BY 1,2,3");
                let index = all(
                    &store.db,
                    "SELECT key,worktree_id,path FROM main.test_file_keys
                     INDEXED BY test_file_keys_by_key WHERE key>'' ORDER BY 1,2,3",
                );
                let mut names = [removed, dirty];
                names.iter_mut().for_each(|n| n.sort_by(|a, b| a.path.cmp(&b.path)));
                said.push((rows, index, names, moved));
            }
            assert_eq!(said[0], said[1], "{label}");
        }
        for store in &stores {
            let ok: String = (store.db)
                .query_row("PRAGMA main.integrity_check", [], |r| r.get(0))
                .unwrap();
            assert_eq!(ok, "ok", "seed {seed}");
        }
    }
    println!("{short} rows took the short way");
    assert!(short > 2000, "only {short} rows took the short way");
}

fn crate_hide(db: &Connection) {
    squeal_store::withdrawn::hide(db, false).unwrap();
}
