//! 032-1390. What a take-over wrote with its proof is not proven again in the
//! same transaction, and comes to the very rows that a second look leaves.
use super::*;
use crate::{
    inventory::witness::{REHASHES, clear},
    random::Random,
};
use dormant::take_over;
use squeal_engine::outcomes::Known;

fn known(run: &str, key: &str, outcomes: &[Outcome]) -> Known {
    let states = outcomes.iter().enumerate().map(|(i, &outcome)| State {
        check: match i {
            0 => Check::File,
            i => Check::Test(format!("test {i}").into()),
        },
        outcome,
        duration_ms: Some(1.5),
        summary: (outcome == Outcome::Fail).then(|| "no".into()),
        location: None,
        fingerprint: None,
    });
    Known {
        run: Provenance {
            worktree: if run == "own" { ROOT } else { PEER }.into(),
            run_id: run.into(),
            revision: 1,
            commit: Some("c".into()),
            dirty: false,
        },
        recorded_at: 2,
        seen_at: None,
        key: Some(key.into()),
        remote: None,
        states: states.collect(),
    }
}

fn start(db: &Connection) {
    db.execute_batch(
        "INSERT INTO runs VALUES ('run','peer',1,'[]',NULL,'logs',1,2,'completed');
         INSERT INTO runs VALUES ('old','peer',1,'[]',NULL,'logs',1,2,'completed');
         INSERT INTO runs VALUES ('own','root',1,'[]',NULL,'logs',1,2,'completed');",
    )
    .unwrap();
}

fn file(i: usize) -> TestFileRef {
    TestFileRef::new("app", format!("{i:03}.js"))
}

fn list(tx: &Transaction<'_>, i: usize, key: Option<&str>, pending: Option<&str>) {
    tx.execute(
        "INSERT OR REPLACE INTO main.test_file_keys VALUES ('root','app',?,?,3,?)",
        params![file(i).path, key, pending],
    )
    .unwrap();
}

#[test]
fn a_start_proves_each_file_once_and_the_next_listing_none() {
    const N: usize = 40;
    let mut db = database();
    start(&db);
    clear();
    let tx = db.transaction().unwrap();
    let mut files = HashMap::new();
    for i in 0..N {
        list(&tx, i, Some(K), None);
        files.insert(file(i), known("run", K, &[Outcome::Pass; 3]));
    }
    REHASHES.take();
    let none = HashSet::new();
    let (_, proven) = take_over(&tx, ROOT, &files, (3, 5), false, &none).unwrap();
    reclassify_beside(&tx, ROOT, &[], Files::All, &proven).unwrap();
    assert_eq!(REHASHES.take(), N, "a start");
    reclassify(&tx, ROOT, &[]).unwrap();
    assert_eq!(REHASHES.take(), 0, "the next listing");
    // Its memory of the rows is no proof: a changed row counts at once.
    tx.execute(
        "UPDATE main.known_states SET duration_ms=9 WHERE check_id=2",
        [],
    )
    .unwrap();
    reclassify(&tx, ROOT, &[]).unwrap();
    let sql = "SELECT count(*) FROM known_states WHERE validity='current'";
    let current: i64 = tx.query_row(sql, [], |r| r.get(0)).unwrap();
    assert_eq!(current, 3 * (N as i64 - 1));
}

/// Everything that the store holds, without the nonce of the marker.
fn store(tx: &Transaction<'_>) -> Vec<(String, Vec<Vec<Cell>>)> {
    let names = rows(
        tx,
        "SELECT name FROM main.sqlite_schema WHERE type='table' ORDER BY name",
    );
    let names = names.into_iter().map(|row| match &row[0] {
        Cell::Text(name) => name.clone(),
        _ => unreachable!(),
    });
    let read = |name: String| {
        let mut all = rows(tx, &format!("SELECT * FROM main.\"{name}\""));
        if name == "meta" {
            all.retain(|r| r[0] != Cell::Text("states-marker.root".into()));
        }
        (name, all)
    };
    names.map(read).collect()
}

/// A worktree with rows of every kind, and the hits that its listing brings.
fn worktree(tx: &Transaction<'_>, r: &mut Random) -> HashMap<TestFileRef, Known> {
    use Outcome::{Fail, Pass, Skip, Unknown};
    let outcomes = |r: &mut Random| {
        let mut all = vec![r.of(&[Pass, Pass, Pass, Pass, Pass, Pass, Fail, Unknown])];
        for _ in 0..r.below(4) {
            all.push(r.of(&[Pass, Pass, Pass, Pass, Pass, Pass, Skip, Fail, Unknown]));
        }
        all
    };
    let (mut before, mut hits) = (HashMap::new(), HashMap::new());
    for i in 0..(2 + r.below(8)) {
        if r.below(3) == 0 {
            list(tx, i, Some("k0"), None);
            let k = known(r.of(&["old", "own"]), "k0", &outcomes(r));
            before.insert(file(i), k);
        }
    }
    dormant::adopt(tx, ROOT, &before, 2, 3).unwrap();
    for i in 0..10 {
        let pending = r.of(&[None, None, Some("queued"), Some("running")]);
        let key = r.of(&[
            Some(K),
            Some(K),
            Some(K),
            Some(K),
            Some(K),
            Some("k0"),
            Some("k2"),
            None,
        ]);
        if r.below(8) != 0 {
            list(tx, i, key, pending);
        }
        if r.below(5) != 0 {
            let run = r.of(&["run", "run", "own", "gone"]);
            hits.insert(file(i), known(run, K, &outcomes(r)));
        }
    }
    if r.below(4) == 0 {
        let sql = "UPDATE main.known_states SET summary='damaged' WHERE check_id%3=0";
        tx.execute(sql, []).unwrap();
    }
    tx.execute("UPDATE main.known_states SET validity='stale'", [])
        .unwrap();
    hits
}

#[test]
fn a_start_leaves_the_rows_of_a_second_look() {
    let (mut stood, mut others) = (0, 0);
    for seed in 1..=400 {
        let mut r = Random::seeded(seed);
        let mut db = database();
        start(&db);
        clear();
        let tx = db.transaction().unwrap();
        let hits = worktree(&tx, &mut r);
        let payable = hits.keys().filter(|_| r.below(2) == 0).cloned().collect();
        let tentative = r.below(4) == 0;
        let (_, proven) = take_over(&tx, ROOT, &hits, (3, 5), tentative, &payable).unwrap();
        stood += proven.len();
        others += hits.len() - proven.len();
        let listed: Vec<_> = hits.keys().cloned().collect();
        for way in 0..3 {
            let look = |proven: &Proven, cached: bool| {
                if !cached {
                    clear();
                }
                tx.execute_batch("SAVEPOINT look").unwrap();
                let start = tx.total_changes();
                match way {
                    0 => reclassify_beside(&tx, ROOT, &[], Files::All, proven).unwrap(),
                    1 => reclassify_partial(&tx, ROOT, proven).unwrap(),
                    _ => {
                        let known = keys(&tx, ROOT);
                        let mut listed = listed.clone();
                        listed.retain(|f| known.iter().any(|k| k.0 == f.path));
                        let files = Files::Changed(&listed);
                        reclassify_beside(&tx, ROOT, &[], files, proven).unwrap();
                    }
                }
                let found = (tx.total_changes() - start, store(&tx));
                tx.execute_batch("ROLLBACK TO look; RELEASE look").unwrap();
                found
            };
            // Way 0 starts from the rows that the take-over remembers.
            let (remembered, once) = (look(&Proven::new(), true), look(&proven, true));
            let whole = look(&Proven::new(), false);
            assert!(remembered == whole, "seed {seed}, way {way}, remembered");
            assert!(once == whole, "seed {seed}, way {way}");
        }
    }
    assert!(stood > 400 && others > 400, "{stood} {others}");
}
