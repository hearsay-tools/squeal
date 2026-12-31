//! 032-1220. The first engine at a store with old random names forgets them.
use super::*;
use squeal_json::{array, object};

fn text(db: &rusqlite::Connection, sql: &str) -> Vec<Option<String>> {
    let mut query = db.prepare(sql).unwrap();
    let rows = query.query_map([], |r| r.get(0)).unwrap();
    rows.map(Result::unwrap).collect()
}

#[test]
fn a_start_forgets_them_once_and_takes_the_keys_of_every_worktree() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = writer::Writers::open(&scratch).unwrap();
    let writer = writers.writer(StoreKind::Main);
    let start = |incarnation: &str| {
        let env = squeal_worktree::WorktreeEnv::new(
            root.clone(),
            tmp.path().into(),
            tmp.path().into(),
            "/usr/bin/git".into(),
            Some("/usr/bin/true".into()),
            Default::default(),
        );
        let reg = Registration::new(env.unwrap(), "/unused".into(), incarnation.into());
        Journal::start(&scratch, &writer, reg, 0, 100).unwrap()
    };
    let first = start("first");
    let own = first.engine.worktree().to_owned();
    first.retire().unwrap();
    let job = Job::new("a", Priority::Ledger, move |tx| {
        let names = |path: &str, count: usize| {
            let made = (0..count).map(|n| format!("tmp/{n:08x}-6a0c-4d53-9c1e-2f3f5a7d8e90"));
            let paths: Vec<_> = made.chain(["src/x".to_owned()]).collect();
            object! {"testFile" => object! {"project" => "app", "path" => path}, "paths" => paths}
        };
        let rows = array![names("many.js", 300), names("few.js", 9)];
        let delta = inventory::Delta::new(Some(&object! {"observed" => rows}), vec![]).unwrap();
        delta.merge(tx)?;
        for id in [own.as_str(), "peer"] {
            let put = "INSERT INTO worktree_environment_hashes VALUES (?,'app','h',0)";
            tx.execute(put, [id])?;
            for path in ["few.js", "many.js"] {
                let put = "INSERT INTO main.test_file_keys VALUES (?,'app',?,'k',1,NULL)";
                tx.execute(put, [id, path])?;
            }
        }
        Ok(())
    });
    Request::new(job).wait(&writer).unwrap();

    let db = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
    let observed = "SELECT value FROM meta WHERE key='observed.app'";
    let mut after = vec![];
    for incarnation in ["second", "third"] {
        start(incarnation).retire().unwrap();
        let held = text(&db, observed)[0].clone().unwrap();
        let held = squeal_json::parse(&held).unwrap();
        let many = held["many.js"].as_array().unwrap();
        assert_eq!(many.len(), 2, "{many:?}");
        assert!(many[0].as_str().unwrap().starts_with("many.js/made-up:"));
        assert_eq!(many[1], "src/x");
        assert_eq!(held["few.js"].as_array().unwrap().len(), 10);
        after.push(held);
    }
    assert_eq!(after[0], after[1]);
    let keys = |path: &str| {
        let sql = format!("SELECT key FROM test_file_keys WHERE path='{path}'");
        text(&db, &sql)
    };
    assert_eq!(keys("many.js"), [None, None]);
    assert_eq!(keys("few.js"), [Some("k".into()), Some("k".into())]);
    writers.close().unwrap();
}
