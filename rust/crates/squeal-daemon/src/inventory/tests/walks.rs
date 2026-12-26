use super::{database, *};
use squeal_engine::{keying::Imports, revision::Ledger};
use squeal_keys::walk::walk_hash;
use squeal_store::{
    Stored,
    decode::{Encoding, decode},
};

pub(super) fn file() -> TestFileRef {
    TestFileRef::new("app", "t")
}

pub(super) fn view(worktree: &str, key: &str, target: &str) -> Inventory {
    let mut ledger = Ledger::default();
    let path = ledger.intern(b"t").unwrap();
    let dep = ledger.intern(target.as_bytes()).unwrap();
    let row = |path, static_paths, dynamic| {
        std::sync::Arc::new(Imports {
            path,
            static_paths,
            dynamic,
        })
    };
    let imports = [
        row(path, vec![], vec![]),
        row(dep, vec![], vec![]),
        row(path, vec![dep], vec![path]),
    ];
    let walk = capture::pack(&ledger, &imports).unwrap();
    let project = Project {
        hash: "env".into(),
        descriptor: r#"{"browser":false}"#.into(),
        files: r#"["config"]"#.into(),
        roots: r#"["setup"]"#.into(),
        imports: Packed {
            hash: walk.hash.clone(),
            bytes: walk.bytes.clone(),
        }
        .into(),
    };
    Inventory {
        tentative: false,
        partial: false,
        worktree: worktree.into(),
        revision: 42,
        at: 777,
        projects: HashMap::from([("app".into(), project)]),
        files: HashMap::from([(
            file(),
            File {
                never: None,
                pending: None,
                key: Some(key.into()),
                paths: r#"["a","b","t"]"#.into(),
                walk: Some(walk.into()),
                has_view: true,
            },
        )]),
        failed: Default::default(),
    }
}

fn imports(tx: &Transaction<'_>, sql: &str) -> String {
    let blob = tx.query_row(sql, [], |r| r.get(0)).unwrap();
    let decoded = decode(&Stored::Blob(blob), Encoding::DeflateJson)
        .unwrap()
        .unwrap();
    squeal_json::to_string(&decoded)
}

pub(super) fn count(tx: &Transaction<'_>, sql: &str) -> i64 {
    tx.query_row(sql, [], |r| r.get(0)).unwrap()
}

#[test]
fn first_graph_wins_but_a_collision_never_borrows_its_list_proof() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let a = view("a", "same", "a");
    let b = view("b", "same", "b");
    let expected = r#"[["t",["a"],["t"]],["a",[],[]]]"#;
    a.replace(&tx).unwrap();
    let hash: String = tx
        .query_row(
            "SELECT walk_hash FROM test_file_list_walks
         WHERE key='same' AND list_updated_by='a' AND list_updated_at=777",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(hash, walk_hash(expected.as_bytes()));
    b.replace(&tx).unwrap();
    assert_eq!(
        imports(&tx, "SELECT imports FROM test_file_imports"),
        expected
    );
    assert_eq!(
        imports(&tx, "SELECT imports FROM environment_walks"),
        expected
    );
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_list_walks"), 0);
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_keys WHERE revision=42 AND key='same'"
        ),
        2
    );
    a.replace(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_list_walks"), 1);
    let mut partial = view("a", "same", "a");
    partial.files.get_mut(&file()).unwrap().has_view = false;
    partial.replace(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_list_walks"), 0);
    a.replace(&tx).unwrap();
    let mut walkless = view("a", "other", "a");
    walkless.files.get_mut(&file()).unwrap().walk = None;
    walkless.replace(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_list_walks"), 0);
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_own_walks"), 0);
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_imports WHERE key='other'"
        ),
        0
    );
}

#[test]
fn prune_only_superseded_walks_not_other_worktrees_or_shared_lists() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    view("a", "old", "a").replace(&tx).unwrap();
    view("b", "old", "a").replace(&tx).unwrap();
    view("a", "new", "b").replace(&tx).unwrap();
    assert_eq!(count(&tx, "SELECT count(*) FROM test_file_imports"), 2);
    view("a", "latest", "b").replace(&tx).unwrap();
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_imports WHERE key='new'"
        ),
        0
    );
    let mut empty = view("a", "empty", "a");
    empty.files.clear();
    empty.projects.clear();
    assert_eq!(empty.replace(&tx).unwrap(), [file()]);
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM worktree_environment_hashes WHERE worktree_id='a'"
        ),
        0
    );
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM worktree_environment_hashes WHERE worktree_id='b'"
        ),
        1
    );
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_list_walks WHERE key='latest'"
        ),
        1
    );
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_imports WHERE key IN ('old','latest')"
        ),
        2
    );
}

#[test]
fn replay_repairs_peer_rows_even_with_the_same_key_and_timestamp() {
    let mut db = database();
    let tx = db.transaction().unwrap();
    let inv = view("a", "same", "dep");
    inv.replace(&tx).unwrap();
    tx.execute_batch("INSERT INTO test_file_list_package_views VALUES
        ('app','t','[]','old'),('app','other','[]','keep');
        UPDATE test_files SET complete=1,method='peer';
        UPDATE test_file_list_walks SET walk_hash='other',recorded_at=0;
        UPDATE test_file_keys SET pending='queued';
        INSERT INTO test_file_keys VALUES ('a','app','s','gone',1,NULL),('a','app','u','gone',1,NULL);").unwrap();
    assert_eq!(
        inv.replace(&tx).unwrap(),
        [TestFileRef::new("app", "s"), TestFileRef::new("app", "u")]
    );
    assert_eq!(
        count(&tx, "SELECT count(*) FROM test_file_list_package_views"),
        1
    );
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_list_package_views WHERE path='other'"
        ),
        1
    );
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_files WHERE complete=0 AND method='static imports plus declared inputs'"
        ),
        1
    );
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_list_walks WHERE walk_hash<>'other' AND recorded_at=777"
        ),
        1
    );
    assert_eq!(
        count(
            &tx,
            "SELECT count(*) FROM test_file_keys WHERE pending IS NULL AND path='t'"
        ),
        1
    );
    let changes = tx.total_changes();
    inv.replace(&tx).unwrap();
    assert_eq!(tx.total_changes(), changes);
}
