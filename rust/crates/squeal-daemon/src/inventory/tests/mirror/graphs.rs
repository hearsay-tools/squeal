//! 032-1307. Worktrees with different graphs at one key, in the same long
//! sequence with and without the memory of what was compared.
use super::{
    super::super::walks::{REMEMBERS, UNPACKED},
    sequence::{Dice, rows},
    *,
};
use rusqlite::types::Value as Sql;

const TABLES: [&str; 6] = [
    "SELECT * FROM test_file_keys ORDER BY 1,2,3",
    "SELECT * FROM test_files ORDER BY 1,2",
    "SELECT * FROM test_file_list_walks ORDER BY 1,2",
    "SELECT * FROM test_file_own_walks ORDER BY 1,2,3",
    "SELECT * FROM test_file_imports ORDER BY 1,2,3",
    "SELECT * FROM environment_walks ORDER BY 1,2",
];

/// The content of each file names its key and list. Its graph is one of four,
/// also at the same content. Some have no key, and some no view.
fn inventory(tree: &BTreeMap<usize, (usize, usize)>, name: &str, env: usize) -> Inventory {
    let mut inv = listing(name, 0);
    inv.projects.get_mut("app").unwrap().hash = format!("env{env}");
    for (&i, &(content, graph)) in tree {
        let mut row = walks::view(name, "", &format!("dep{content}x{graph}"));
        let mut row = row.files.remove(&walks::file()).unwrap();
        // One key in several environments too: such a row is another one.
        row.key = (content != 5).then(|| format!("f{i}c{content}"));
        row.paths = format!(r#"["dep{content}","t{i}"]"#).into();
        row.has_view = content != 4;
        if row.key.is_none() {
            row.walk = None;
        }
        inv.files.insert(file(i), row);
    }
    inv
}

fn repack(db: &Connection, i: usize) {
    let mut query = (db.prepare("SELECT key,imports FROM test_file_imports WHERE path=?")).unwrap();
    let found = query.query_map([format!("t{i}")], |r| Ok((r.get(0)?, r.get(1)?)));
    let found: Vec<(String, Vec<u8>)> = found.unwrap().collect::<Result<_>>().unwrap();
    for (key, bytes) in found {
        let raw = miniz_oxide::inflate::decompress_to_vec(&bytes).unwrap();
        let bytes = miniz_oxide::deflate::compress_to_vec(&raw, 0);
        let sql = "UPDATE test_file_imports SET imports=? WHERE path=? AND key=?";
        db.execute(sql, rusqlite::params![bytes, format!("t{i}"), key])
            .unwrap();
    }
}

type Seen = Vec<Vec<Vec<Vec<Sql>>>>;

/// What the store has after each step, and how many walks were unpacked.
fn run(seed: u64, remembers: bool, leave: bool) -> (Seen, usize) {
    REMEMBERS.set(remembers);
    super::super::super::walks::forget();
    UNPACKED.take();
    let mut dice = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let mut store = Store::new();
    if leave {
        own::LIMITS.set((0, 0));
    }
    let names = ["a", "b", "c"];
    let tree: BTreeMap<_, _> = (0..8).map(|i| (i, (0, 0))).collect();
    let mut trees = [(tree.clone(), 0), (tree.clone(), 0), (tree, 0)];
    let mut old = trees.clone();
    let mut seen = vec![];
    for step in 0..120 {
        let (who, i) = (dice.roll(3), dice.roll(9));
        let to = (dice.roll(6), dice.roll(4));
        let event = dice.roll(16);
        if event < 5 {
            old[who] = trees[who].clone();
        } else if event > 10 {
            std::mem::swap(&mut trees[who], &mut old[who]);
        }
        let (tree, env) = &mut trees[who];
        match event {
            0..=4 => drop(tree.insert(i, to)),
            5 => drop(tree.remove(&i)),
            6 => *env = (*env + 1) % 2,
            // Another process.
            7 => {
                let sql = [
                    "DELETE FROM test_file_imports WHERE path=?",
                    "DELETE FROM test_file_list_walks WHERE path=?",
                    "DELETE FROM test_files WHERE path=?",
                ][dice.roll(3)];
                store.other.execute(sql, [format!("t{i}")]).unwrap();
            }
            _ => (),
        }
        let mut inv = inventory(tree, names[who], *env);
        inv.at = 1000 + step;
        inv.revision = step;
        inv.tentative = event == 8;
        if event == 9 {
            inv.partial = true;
            inv.files.retain(|f, _| *f == file(i));
        }
        if event == 10 {
            let tx = store.db.transaction().unwrap();
            inv.prepare(&tx, 0, parts::far()).unwrap();
            inv.replace_tracked(&tx).unwrap();
            tx.rollback().unwrap();
            forget();
        }
        if event == 11 {
            let tx = store.db.transaction().unwrap();
            results::invalidate(&tx, names[who], None).unwrap();
            tx.commit().unwrap();
        }
        // Stable stored the same graphs, in its own packing.
        if event == 13 {
            repack(&store.other, i);
        }
        if event == 12 {
            mirror::age();
        }
        if step % 2 == 0 {
            writers::prepare(&mut store, &inv);
        }
        store.publish(&inv);
        seen.push(TABLES.map(|sql| rows(&store.db, sql)).to_vec());
    }
    REMEMBERS.set(true);
    (seen, UNPACKED.take())
}

#[test]
fn what_was_compared_before_changes_no_row() {
    let (mut with, mut without) = (0, 0);
    for seed in 1..=16 {
        let leave = seed % 2 == 0;
        let (expected, before) = run(seed, false, leave);
        let (rows, after) = run(seed, true, leave);
        for (step, (now, then)) in rows.iter().zip(&expected).enumerate() {
            assert!(now == then, "seed {seed} step {step}");
        }
        with += after;
        without += before;
    }
    assert!(
        with * 2 < without,
        "unpacked {with} walks, before {without}"
    );
}

/// 032-1307. The first graph at a key wins, and worktrees of one commit can
/// have different ones. Each publication of the others unpacked both again.
#[test]
fn two_graphs_are_unpacked_once_to_compare_them() {
    let mut store = Store::new();
    let (a, mut b) = (listing("a", 20), listing("b", 20));
    let graph = |target: &str| {
        walks::view("", "", target).files[&walks::file()]
            .walk
            .clone()
    };
    let others = |b: &mut Inventory| {
        for (file, row) in &mut b.files {
            row.walk = graph(&file.path);
        }
    };
    others(&mut b);
    let unpacked = |store: &mut Store, inv: &mut Inventory| {
        UNPACKED.take();
        inv.at += 1;
        let tx = store.db.transaction().unwrap();
        inv.prepare(&tx, 0, parts::far()).unwrap();
        tx.commit().unwrap();
        store.publish(inv);
        UNPACKED.take()
    };
    let mut a = a;
    assert_eq!(unpacked(&mut store, &mut a), 0);
    assert_eq!(unpacked(&mut store, &mut b), 20);
    assert_eq!(unpacked(&mut store, &mut b), 0);
    assert_eq!(unpacked(&mut store, &mut a), 0);
    assert_eq!(unpacked(&mut store, &mut b), 0);
    // Yet another graph is a question of its own.
    b.files.get_mut(&file(3)).unwrap().walk = graph("third");
    assert_eq!(unpacked(&mut store, &mut b), 1);
    // Once the winner is gone, the next one is stored and bound.
    rekey(&mut a, 7, "new");
    b.files.remove(&file(7));
    unpacked(&mut store, &mut b);
    unpacked(&mut store, &mut a);
    let row = "SELECT count(*) FROM test_file_imports WHERE key='k7'";
    assert_eq!(store.count(row), 0, "nobody has the key");
    let mut b = listing("b", 20);
    others(&mut b);
    unpacked(&mut store, &mut b);
    assert_eq!(store.count(row), 1);
    let bound = "SELECT count(*) FROM test_file_list_walks WHERE list_updated_by='b'";
    assert_eq!(store.count(bound), 1, "only the walk that is its own");
    // Also after a commit of another process, when each row is read again.
    (store.other.execute("INSERT INTO meta VALUES ('x','y')", [])).unwrap();
    assert_eq!(unpacked(&mut store, &mut b), 0);
    // Stable packs the same graph differently, and each such row stays.
    let raw = br#"[["t",["a"],["t"]],["a",[],[]]]"#;
    let stable = miniz_oxide::deflate::compress_to_vec(raw, 0);
    let sql = "UPDATE test_file_imports SET imports=? WHERE key<>'k7' AND key<>'new'";
    assert_eq!(store.other.execute(sql, [stable]).unwrap(), 19);
    assert_eq!(unpacked(&mut store, &mut a), 1, "one graph and one packing");
    (store.other.execute("DELETE FROM meta WHERE key='x'", [])).unwrap();
    assert_eq!(unpacked(&mut store, &mut a), 0);
    let bound = "SELECT count(*) FROM test_file_list_walks WHERE list_updated_by='a'";
    assert_eq!(store.count(bound), 20, "all of them its own graph");
}
