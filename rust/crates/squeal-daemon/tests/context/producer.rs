use super::{results_fixture::*, *};
use rusqlite::Connection;
use squeal_engine::outcomes::Completion;
use squeal_json::{parse, to_string};

fn setup() -> (
    tempfile::TempDir,
    Scratch,
    ServerGuard,
    Connection,
    External,
) {
    let (tmp, scratch, guard) = fixture();
    let env = env(tmp.path());
    let writers = Writers::open(&scratch).unwrap();
    let ext = inputs(&scratch, &env, 50);
    writers.close().unwrap();
    let mut db = Connection::open_in_memory().unwrap();
    let schema = include_str!("../../../../../test/contracts/store/schema.sql");
    db.execute_batch(
        schema
            .split_once("-- database: store.sqlite")
            .unwrap()
            .1
            .split("-- database: ")
            .next()
            .unwrap(),
    )
    .unwrap();
    let root = env.root().to_str().unwrap();
    let tx = db.transaction().unwrap();
    let id = ledger::register(&tx, root, &format!("{root}/.git"), true, 1).unwrap();
    assert_eq!(id, ext.worktree());
    tx.execute(
        "INSERT INTO revisions VALUES(?,2,2,NULL,0,'watch','[]')",
        [&id],
    )
    .unwrap();
    tx.commit().unwrap();
    produce(&mut db, &id, "own", 10);
    (tmp, scratch, guard, db, ext)
}

fn produce(db: &mut Connection, wt: &str, run: &str, caller: i64) {
    inventory(db, wt, Some("K"));
    let raw = to_string(&report(&[("case", "fail")])).replace(
        r#""stack":null"#,
        &format!(r#""stack":"at src.js:3:9\nat x.js:{caller}:4""#),
    );
    let batch = batch(db, wt, "K", run, Completion::Report(&parse(&raw).unwrap()));
    results_fixture::apply(db, &batch);
}

fn read(db: &mut Connection, ext: &External) -> Result<Registration> {
    let tx = db.transaction()?;
    let key = Key::new(ext.worktree(), "session", "main")?;
    let (facts, seed) = ext.read(&tx, &key, Harness::Codex)?;
    let opened = open(&tx, &key, &Origin::Start { source: None }, &facts)?;
    seed.save(&tx, &opened)?;
    Ok(owed(&tx, &opened.consumer)?.unwrap().seed)
}

#[test]
fn exact_run_only_even_when_peer_matches_time_fingerprint_and_throw() {
    let (_tmp, _scratch, _guard, mut db, ext) = setup();
    let seed = read(&mut db, &ext).unwrap();
    for failure in [&seed.known[0], &seed.recorded().unwrap().known[0]] {
        let facts = failure.recorded.as_ref().expect("own producing run");
        assert_eq!(facts.worktree_id, ext.worktree());
        assert_eq!(facts.revision, 1.);
        assert_eq!(facts.recorded_at, Some(25.));
        assert_eq!(facts.load_per_cpu, None);
        assert_eq!(facts.no_earlier_pass, None);
        assert_eq!(failure.frame.as_ref().unwrap().line, 10.);
        assert!(!failure.recorded_unknown);
    }
    produce(&mut db, "peer", "replacement", 20);
    assert_eq!(history(&mut db, ext.worktree())[0].1.run.run_id, "own");
    let seed = read(&mut db, &ext).unwrap();
    for failure in [&seed.known[0], &seed.recorded().unwrap().known[0]] {
        assert!(failure.recorded.is_none() && failure.recorded_unknown && failure.frame.is_none());
    }
}
