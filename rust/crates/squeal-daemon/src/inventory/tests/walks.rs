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
        runtime: None,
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
        UPDATE main.test_file_keys SET pending='queued';
        INSERT INTO main.test_file_keys VALUES ('a','app','s','gone',1,NULL),('a','app','u','gone',1,NULL);").unwrap();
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

/// One that waits for its key or for a result it does not leave: what settles
/// it looks for the row's own revision.
#[test]
fn the_next_listing_leaves_a_row_that_waits_for_nothing_and_no_other() {
    let own = "SELECT revision FROM test_file_keys";
    for (key, pending, revision) in [
        (Some("same"), None, 42),
        (Some("same"), Some("queued"), 43),
        (None, Some("queued"), 43),
        (None, None, 43),
    ] {
        let mut db = database();
        let tx = db.transaction().unwrap();
        let mut inv = view("a", "same", "dep");
        let file = inv.files.get_mut(&file()).unwrap();
        (file.key, file.pending) = (key.map(Into::into), pending);
        inv.replace(&tx).unwrap();
        assert_eq!(count(&tx, own), 42);
        inv.revision = 43;
        inv.replace(&tx).unwrap();
        assert_eq!(count(&tx, own), revision, "{key:?} {pending:?}");
        let listed = "SELECT CAST(value AS INTEGER) FROM meta WHERE key='dev.ledger.a.listed'";
        assert_eq!(count(&tx, listed), 43);
    }
}

/// A save elsewhere listed the queued file again, with the same key. Then the
/// result came from another worktree: `status --wait` waited until it gave up.
#[test]
fn a_result_ends_a_queue_that_a_later_listing_found_unchanged() {
    use squeal_engine::outcomes::{Check, Known, Outcome, Provenance, State};
    let mut db = database();
    let tx = db.transaction().unwrap();
    let run = "INSERT INTO runs VALUES ('run','b',1,'[]',NULL,'logs',1,2,'completed')";
    tx.execute(run, []).unwrap();
    let known = Known {
        key: Some("same".into()),
        run: Provenance {
            worktree: "b".into(),
            run_id: "run".into(),
            revision: 1,
            commit: None,
            dirty: false,
        },
        recorded_at: 2,
        seen_at: None,
        remote: None,
        states: vec![State {
            check: Check::File,
            outcome: Outcome::Pass,
            duration_ms: None,
            location: None,
            summary: None,
            fingerprint: None,
        }],
    };
    let hits = HashMap::from([(file(), known)]);
    let mut inv = view("a", "same", "dep");
    inv.files.get_mut(&file()).unwrap().pending = Some("queued");
    let queued = "SELECT count(*) FROM test_file_keys WHERE key='same' AND pending='queued'";
    // First the result is new here, then this worktree has it already.
    for (listed, taken) in [(43, true), (44, false)] {
        inv.revision = listed - 1;
        inv.replace(&tx).unwrap();
        inv.revision = listed;
        inv.replace(&tx).unwrap();
        assert_eq!(count(&tx, queued), 1);
        let payable = [file()].into();
        let (kept, _) =
            crate::results::dormant::adopt_inventory(&tx, "a", &hits, listed, 101, false, &payable)
                .unwrap();
        assert_eq!(kept.is_empty(), taken);
        assert_eq!(count(&tx, queued), 0, "taken: {taken}");
    }
}

#[test]
fn new_graphs_use_level_three_without_changing_the_walk_hash() {
    use miniz_oxide::{deflate::compress_to_vec, inflate::decompress_to_vec};
    let mut ledger = Ledger::default();
    let imports = (0..100)
        .map(|i| {
            let path = ledger
                .intern(format!("src/components/{i}/main.ts").as_bytes())
                .unwrap();
            std::sync::Arc::new(Imports {
                path,
                static_paths: vec![path],
                dynamic: vec![],
            })
        })
        .collect::<Vec<_>>();
    let packed = capture::pack(&ledger, &imports).unwrap();
    let raw = decompress_to_vec(&packed.bytes).unwrap();
    assert_eq!(packed.hash, walk_hash(&raw));
    assert_ne!(compress_to_vec(&raw, 6), compress_to_vec(&raw, 3));
    assert!(packed.bytes == compress_to_vec(&raw, 3));
}

#[test]
fn an_old_encoding_keeps_the_binding_only_for_one_exact_graph_and_environment() {
    use miniz_oxide::deflate::compress_to_vec;
    let a = view("a", "same", "a");
    let raw = br#"[["t",["a"],["t"]],["a",[],[]]]"#;
    let old = compress_to_vec(raw, 0);
    assert_ne!(a.files[&file()].walk.as_ref().unwrap().bytes, old);
    let bound = "SELECT count(*) FROM test_file_list_walks";
    for (bytes, env, expected) in [
        (old.clone(), "env", 1),
        (old.clone(), "another", 0),
        (old[..old.len() - 1].to_vec(), "env", 0),
        ([&old[..], &[0]].concat(), "env", 0),
        (compress_to_vec(&raw.repeat(100), 0), "env", 0),
        (vec![255; 10], "env", 0),
    ] {
        // Each bad blob must dislodge a real pre-existing binding.
        let mut db = database();
        let tx = db.transaction().unwrap();
        a.replace(&tx).unwrap();
        assert_eq!(count(&tx, bound), 1);
        tx.execute(
            "UPDATE test_file_imports SET imports=?,environment=?",
            rusqlite::params![bytes, env],
        )
        .unwrap();
        forget(); // A restart has no in-memory proof of the prior bytes.
        view("b", "same", "a").replace(&tx).unwrap();
        assert_eq!(count(&tx, bound), expected);
        assert_eq!(
            count(
                &tx,
                "SELECT count(*) FROM test_file_list_walks
            JOIN test_files USING(project,path) WHERE updated_by='a' AND list_updated_by='a'
            AND updated_at=list_updated_at AND recorded_at=updated_at"
            ),
            expected
        );
        let stored: Vec<u8> = tx
            .query_row("SELECT imports FROM test_file_imports", [], |r| r.get(0))
            .unwrap();
        assert_eq!(stored, bytes);
    }
}
