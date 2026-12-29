//! The same long sequence in two stores: one forgets the mirror before every
//! job, so each publication there is a full one.
use super::{super::super::mirror, *};
use rusqlite::types::Value as Sql;

/// A small xorshift. The seed names a failure.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 % n as u64).unwrap()
    }
}

/// What one worktree has on disk: the content of each file, or its walk.
#[derive(Clone)]
struct Tree {
    name: &'static str,
    files: BTreeMap<usize, usize>,
    env: usize,
    revision: i64,
}
impl Tree {
    fn inventory(&self, at: i64, tentative: bool) -> Inventory {
        let mut inv = listing(self.name, 0);
        inv.at = at;
        inv.revision = self.revision;
        inv.tentative = tentative;
        inv.projects.get_mut("app").unwrap().hash = format!("env{}", self.env);
        for (&i, &content) in &self.files {
            // Every third content has another list and walk. One in seven has
            // no usable key, one in five no view.
            let target = format!("dep{}", content / 3);
            let mut row = walks::view(self.name, "", &target);
            let mut row = row.files.remove(&walks::file()).unwrap();
            row.key = (content % 7 != 6).then(|| format!("e{}f{i}c{content}", self.env));
            row.paths = format!(r#"["{target}","t{i}"]"#).into();
            row.has_view = content % 5 != 4;
            if row.key.is_none() || tentative {
                row.walk = None;
            }
            inv.files.insert(file(i), row);
        }
        inv
    }
}

fn rows(db: &Connection, sql: &str) -> Vec<Vec<Sql>> {
    let mut query = db.prepare(sql).unwrap();
    let n = query.column_count();
    let rows = query.query_map([], |r| (0..n).map(|i| r.get(i)).collect());
    rows.unwrap().collect::<Result<_>>().unwrap()
}
/// Every row that a reader can reach, of each table a publication writes. A
/// full sweep drops the walks of a withdrawn key and the next publication
/// writes them again, so the time of a walk's first write can differ. A list
/// and binding can now retain an earlier producer too. Compare the binding
/// to its actual write, and check the producer on each publication below.
const REACHED: [&str; 9] = [
    "SELECT * FROM test_file_keys ORDER BY 1,2,3",
    "SELECT project,path,closure_paths,complete,method FROM test_files ORDER BY 1,2",
    "SELECT w.project,w.path,key,walk_hash,list_updated_by=updated_by,
        list_updated_at=updated_at,recorded_at=updated_at
        FROM test_file_list_walks w LEFT JOIN test_files USING(project,path) ORDER BY 1,2",
    "SELECT * FROM test_file_list_package_views ORDER BY 1,2",
    "SELECT * FROM test_file_own_walks ORDER BY 1,2,3",
    "SELECT * FROM environments ORDER BY 1",
    "SELECT project,environment,files,roots,imports FROM environment_walks e WHERE EXISTS (SELECT 1 FROM worktree_environment_hashes h
        WHERE h.project=e.project AND h.hash=e.environment) ORDER BY 1,2",
    "SELECT * FROM worktree_environment_hashes ORDER BY 1,2",
    "SELECT project,path,key,environment,imports FROM test_file_imports i WHERE EXISTS (SELECT 1 FROM test_file_keys k
        WHERE k.key=i.key AND k.project=i.project AND k.path=i.path) ORDER BY 1,2,3",
];
const ORPHANS: &str = "SELECT project,path,key FROM test_file_imports i WHERE NOT EXISTS
    (SELECT 1 FROM test_file_keys k WHERE k.key=i.key AND k.project=i.project AND k.path=i.path)
    ORDER BY 1,2,3";

fn compare(full: &Store, narrow: &Store, step: &str) {
    for sql in REACHED {
        let kept = rows(&narrow.db, sql);
        let expected = rows(&full.db, sql);
        // A tentative publication supplies keys but no walks. It can name
        // an old walk again that only the full pass had already removed.
        if sql.contains("_walks e") || sql.contains("test_file_imports i") {
            for row in expected {
                assert!(kept.contains(&row), "{step}: missing {row:?}");
            }
        } else {
            assert_eq!(kept, expected, "{step}: {sql}");
        }
    }
}

// Only a previous write reachable at this key may stand for the publisher.
// A later withdrawal can end that trust until the next publication.
fn check_producers(store: &Store, inv: &Inventory, step: &str) {
    if inv.tentative {
        return;
    }
    let mut trusted = store
        .db
        .prepare(
            "SELECT 1 FROM test_files t WHERE project=?1 AND path=?2 AND
         (updated_by=?3 OR EXISTS (SELECT 1 FROM test_file_keys p WHERE
          p.worktree_id=t.updated_by AND p.project=?1 AND p.path=?2 AND p.key=?4))",
        )
        .unwrap();
    for (f, row) in &inv.files {
        let args = params![f.project, f.path, inv.worktree, row.key];
        assert!(trusted.exists(args).unwrap(), "{step}: {f:?}");
    }
}

#[test]
fn a_long_sequence_leaves_what_full_publications_leave() {
    for seed in 1..=12 {
        run(seed);
    }
}

fn run(seed: u64) {
    let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let (mut full, mut narrow) = (Store::new(), Store::new());
    for store in [&full, &narrow] {
        store.db.execute_batch("CREATE TEMP TRIGGER protect_named BEFORE DELETE ON main.test_file_imports
        WHEN EXISTS (SELECT 1 FROM test_file_keys WHERE key=OLD.key AND project=OLD.project AND path=OLD.path)
        BEGIN SELECT RAISE(ABORT, 'deleted a named walk'); END").unwrap();
    }
    let tree = |name| Tree {
        name,
        files: (0..12).map(|i| (i, 0)).collect(),
        env: 0,
        revision: 1,
    };
    let mut trees = [tree("a"), tree("b"), tree("c")];
    let mut old = trees.clone();
    let (mut skipped, mut silent) = (0, 0);
    for step in 0..160 {
        let who = dice.roll(3);
        let at = 1000 + step;
        let (i, content) = (dice.roll(14), dice.roll(30));
        let event = dice.roll(15);
        let mut sql = None;
        let mut fail = false;
        let tree = &mut trees[who];
        match event {
            // An edit, a new file or a rename.
            0..=3 => {
                old[who] = tree.clone();
                tree.files.insert(i, content);
            }
            4 => {
                old[who] = tree.clone();
                if let Some(content) = tree.files.remove(&i) {
                    tree.files.insert(20 + i, content);
                }
            }
            5 => drop(tree.files.remove(&i)),
            6 => std::mem::swap(tree, &mut old[who]),
            7 => tree.env = (tree.env + 1) % 3,
            // Another process: a prune, another producer, a package view.
            8 => {
                sql = Some(match dice.roll(4) {
                    0 => format!("DELETE FROM test_file_imports WHERE path='t{i}'"),
                    1 => format!("DELETE FROM test_files WHERE path='t{i}'"),
                    2 => format!(
                        "UPDATE test_files SET updated_by='x',updated_at=1,complete=1,
                         closure_paths='[]' WHERE path='t{i}'"
                    ),
                    _ => format!("DELETE FROM test_file_list_walks WHERE path='t{i}'"),
                });
            }
            9 => fail = true,
            // Stable names a live walk or withdraws its key on another connection.
            12 => {
                sql = Some(format!(
                    "INSERT OR REPLACE INTO test_file_keys
                SELECT 'stable',project,path,key,1,NULL FROM test_file_keys
                WHERE path='t{i}' AND key IS NOT NULL AND worktree_id<>'stable'
                ORDER BY worktree_id LIMIT 1"
                ))
            }
            13 => {
                sql = Some(format!(
                    "DELETE FROM test_file_keys WHERE worktree_id='stable' AND path='t{i}'"
                ))
            }
            _ => (),
        }
        if dice.roll(2) == 0 {
            tree.revision += 1;
        }
        let tentative = event == 10;
        let mut inventory = tree.inventory(at, tentative);
        if event == 11 {
            inventory.partial = true;
            inventory.files.retain(|f, _| *f == file(i));
        }
        let withdraw = dice.roll(4);
        let label = format!("seed {seed} step {step} event {event} of {}", tree.name);
        // The mirror is this thread's: give each store its turn alone.
        let mut kept = None;
        for store in [&mut full, &mut narrow] {
            let whole = kept.is_none();
            if whole {
                kept = Some(mirror::swap(Default::default()));
            } else {
                mirror::swap(kept.take().unwrap());
            }
            if let Some(sql) = &sql {
                store.other.execute_batch(sql).unwrap();
            }
            let tx = store.db.transaction().unwrap();
            match withdraw {
                0 => drop(results::invalidate(&tx, &inventory.worktree, None).unwrap()),
                1 => {
                    results::invalidate_files(&tx, &inventory.worktree, &[file(i)]).unwrap();
                }
                _ => (),
            }
            tx.commit().unwrap();
            if fail {
                let tx = store.db.transaction().unwrap();
                inventory.prepare(&tx, 0, parts::far()).unwrap();
                inventory.replace_tracked(&tx).unwrap();
                tx.rollback().unwrap();
                // As the writer's next connection does.
                forget();
            }
            LOOKED.take();
            TEXTS.take();
            store.publish(&inventory);
            check_producers(store, &inventory, &label);
            silent += usize::from(!whole && TEXTS.take() == 0);
            if whole {
                forget();
            } else if LOOKED.take().0 == 0 {
                skipped += 1;
            }
        }
        compare(&full, &narrow, &label);
    }
    assert!(silent > 20, "{silent} of 160 publications wrote no text");
    assert!(skipped > 40, "{skipped} of 160 sweeps were not whole");
    // A sweep leaves delisted files alone. Key every path, including the
    // renamed ones, to compare even the rows that no reader can reach.
    for store in [&mut narrow, &mut full] {
        for tree in &trees {
            store.publish(&tree.inventory(5000, false));
        }
        mirror::age();
        store.publish(&listing("all", 34));
        forget();
    }
    compare(&full, &narrow, &format!("seed {seed} at the end"));
    for sql in [
        "SELECT project,path,key,environment,imports FROM test_file_imports ORDER BY 1,2,3",
        "SELECT project,environment,files,roots,imports FROM environment_walks ORDER BY 1,2",
    ] {
        assert_eq!(rows(&full.db, sql), rows(&narrow.db, sql), "seed {seed}");
    }
    assert!(rows(&full.db, ORPHANS).is_empty());
    assert_eq!(
        rows(&narrow.db, ORPHANS),
        rows(&full.db, ORPHANS),
        "seed {seed}"
    );
}
