//! 032-554. What a publication leaves out is what a full one would have left
//! as it was.
use super::{
    super::{made::TEXTS, sweep::LOOKED},
    super::{mirror, own, walks::UNPACKED},
    *,
};
use crate::{results, sql_budget::HOOKS_READ};
use squeal_store::repos::TestFileRef;
use std::{collections::BTreeMap, path::Path, time::Instant};
mod graphs;
mod peers;
mod sequence;
mod sweeps;
mod writers;

/// Two connections to one store file, as this writer and another process.
pub(super) struct Store {
    pub db: Connection,
    pub other: Connection,
    _dir: tempfile::TempDir,
}
impl Store {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let open = || {
            let db = Connection::open(dir.path().join("store.sqlite")).unwrap();
            db.execute_batch("PRAGMA journal_mode=WAL; PRAGMA synchronous=OFF")
                .unwrap();
            db
        };
        let (db, other) = (open(), open());
        let sql = include_str!("../../../../../../test/contracts/store/schema.sql");
        db.execute_batch(sql.split("-- database: code.sqlite").next().unwrap())
            .unwrap();
        forget();
        own::clear();
        own::LIMITS.set(HOOKS_READ);
        mirror::age();
        Self {
            db,
            other,
            _dir: dir,
        }
    }
    pub fn publish(&mut self, inv: &Inventory) {
        let tx = self.db.transaction().unwrap();
        let (removed, dirty) = inv.replace_tracked(&tx).unwrap();
        results::reclassify_files(&tx, &inv.worktree, &removed, &dirty).unwrap();
        inv.sweep_all(&tx).unwrap();
        tx.commit().unwrap();
    }
    pub fn count(&self, sql: &str) -> i64 {
        self.db.query_row(sql, [], |r| r.get(0)).unwrap()
    }
}

/// `n` files, each with a key, a list and a walk of its own.
pub(super) fn listing(worktree: &str, n: usize) -> Inventory {
    let mut inv = walks::view(worktree, "k", "a");
    let row = inv.files.remove(&walks::file()).unwrap();
    inv.projects.get_mut("app").unwrap().descriptor =
        r#"{"project":"app","runnerName":"vitest"}"#.into();
    for i in 0..n {
        let row = File {
            never: None,
            pending: None,
            key: Some(format!("k{i}")),
            paths: format!(r#"["a","t{i}"]"#).into(),
            walk: row.walk.clone(),
            has_view: true,
        };
        inv.files.insert(file(i), row);
    }
    inv
}
pub(super) fn file(i: usize) -> TestFileRef {
    TestFileRef::new("app", format!("t{i}"))
}
fn rekey(inv: &mut Inventory, i: usize, key: &str) {
    inv.files.get_mut(&file(i)).unwrap().key = Some(key.into());
    inv.at += 1;
}
const WALKS: &str = "SELECT count(*) FROM test_file_imports";

/// Texts built and rows changed in the tables of lists and walks.
fn cost(store: &mut Store, inv: &Inventory) -> (usize, i64) {
    TEXTS.take();
    let [lists, bindings, walks, _, _] = writers::changes(store, inv);
    (TEXTS.take(), lists + bindings + walks)
}

#[test]
fn a_publication_writes_only_what_moved() {
    let mut store = Store::new();
    let (mut a, mut b) = (listing("a", 50), listing("b", 50));
    assert_eq!(cost(&mut store, &a), (50, 150));
    a.at += 1;
    assert_eq!(cost(&mut store, &a), (0, 0), "nothing moved");
    rekey(&mut a, 7, "new");
    // The producer's stamp, the binding, the new walk and the old one.
    assert_eq!(cost(&mut store, &a), (0, 4), "the same list at a new key");
    rekey(&mut a, 7, "newer");
    a.files.get_mut(&file(7)).unwrap().paths = r#"["b","t7"]"#.into();
    assert_eq!(cost(&mut store, &a), (1, 4), "another list");
    // Only the list at the different key needs a new producer.
    b.files.get_mut(&file(7)).unwrap().paths = r#"["b","t7"]"#.into();
    assert_eq!(cost(&mut store, &b), (0, 3));
    assert_eq!(cost(&mut store, &b), (0, 0));
    a.at += 1;
    assert_eq!(cost(&mut store, &a), (0, 2));
    // Nothing is proven after a commit of another process.
    (store.other.execute("INSERT INTO meta VALUES ('x','y')", [])).unwrap();
    a.at += 1;
    assert_eq!(cost(&mut store, &a), (50, 100));
}

/// 032-1307. The first graph at a key wins, and worktrees of one commit can
/// have different ones. Each publication of the others unpacked both again.
#[test]
fn another_graph_at_a_key_is_compared_once() {
    let mut store = Store::new();
    let (a, mut b) = (listing("a", 20), listing("b", 20));
    let graph = |target| {
        walks::view("", "", target).files[&walks::file()]
            .walk
            .clone()
    };
    b.files.values_mut().for_each(|f| f.walk = graph("other"));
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
    b.files.values_mut().for_each(|f| f.walk = graph("other"));
    unpacked(&mut store, &mut b);
    assert_eq!(store.count(row), 1);
    let bound = "SELECT count(*) FROM test_file_list_walks WHERE list_updated_by='b'";
    assert_eq!(store.count(bound), 1, "only the walk that is its own");
    // Nothing is known after a commit of another process.
    (store.other.execute("INSERT INTO meta VALUES ('x','y')", [])).unwrap();
    assert_eq!(unpacked(&mut store, &mut b), 19);
}

/// A sweep goes on in jobs of its own, also after a withdrawal of the keys.
#[test]
fn a_walk_that_a_late_sweep_dropped_is_stored_again() {
    for whole in [true, false] {
        let mut store = Store::new();
        let mut a = listing("a", 5);
        store.publish(&a);
        rekey(&mut a, 3, "new");
        if whole {
            mirror::age();
        }
        let tx = store.db.transaction().unwrap();
        a.replace_tracked(&tx).unwrap();
        let sweep = a.sweep(&tx).unwrap().unwrap();
        results::invalidate(&tx, "a", None).unwrap();
        assert!(results::settle(&tx, "a").unwrap());
        assert!(sweep.until(&tx, parts::far()).unwrap().is_none());
        tx.commit().unwrap();
        let kept = "SELECT count(*) FROM test_file_imports WHERE key='new'";
        assert_eq!(
            store.count(kept),
            i64::from(!whole),
            "a point sweep only considers the old key"
        );
        a.at += 1;
        store.publish(&a);
        assert_eq!(store.count(kept), 1);
        assert_eq!(store.count(WALKS), 5);
    }
}

#[test]
fn a_sweep_looks_only_at_files_whose_keys_moved() {
    let mut store = Store::new();
    let (mut a, b) = (listing("a", 50), listing("b", 50));
    store.publish(&a);
    store.publish(&b);
    LOOKED.take();
    store.publish(&a);
    assert_eq!(LOOKED.take(), (0, 0), "nothing moved");
    rekey(&mut a, 7, "new");
    store.publish(&a);
    assert_eq!(LOOKED.take(), (0, 1));
    assert_eq!(store.count(WALKS), 51, "the peer still has the old key");
    rekey(&mut a, 7, "newer");
    store.publish(&a);
    assert_eq!(LOOKED.take(), (0, 1));
    assert_eq!(store.count(WALKS), 51, "no key names the walk in between");
}

#[test]
fn a_walk_of_a_delisted_file_goes_with_the_next_worktree_that_keys_it() {
    let mut store = Store::new();
    let (mut a, mut b) = (listing("a", 5), listing("b", 5));
    rekey(&mut a, 3, "only a");
    store.publish(&a);
    store.publish(&b);
    a.files.remove(&file(3));
    store.publish(&a);
    let left = "SELECT count(*) FROM test_file_imports WHERE key='only a'";
    assert_eq!(store.count(left), 1, "delisting leaves the last walk alone");
    b.at += 1;
    store.publish(&b);
    assert_eq!(store.count(left), 0);
}

#[test]
fn a_foreign_commit_or_reopen_loses_the_proof_not_the_sweep_clock() {
    let mut store = Store::new();
    let a = listing("a", 5);
    let orphan = "INSERT INTO test_file_imports SELECT project,path,'lost',environment,imports,1
        FROM test_file_imports WHERE path='t2' AND key='k2'";
    store.publish(&a);
    store.other.execute(orphan, []).unwrap();
    store.publish(&a);
    assert_eq!(store.count(WALKS), 6, "another connection committed");
    forget();
    store.publish(&a);
    assert_eq!(store.count(WALKS), 6, "a new connection");
    mirror::age();
    store.publish(&a);
    assert_eq!(store.count(WALKS), 5);
}

#[test]
fn a_moved_environment_waits_for_the_next_whole_sweep() {
    let mut store = Store::new();
    let mut a = listing("a", 5);
    store.publish(&a);
    a.projects.get_mut("app").unwrap().hash = "env2".into();
    for i in 0..5 {
        rekey(&mut a, i, &format!("n{i}"));
    }
    store.publish(&a);
    let walks = "SELECT count(*) FROM environment_walks";
    assert_eq!(store.count(walks), 2);
    mirror::age();
    store.publish(&a);
    assert_eq!(store.count(walks), 1);
    assert_eq!(store.count(WALKS), 5);
}

/// The mirror relies on it: this connection has no other writer of the shared
/// rows. A new one must take and keep the mirror, or `forget` it.
#[test]
fn only_this_directory_writes_the_shared_rows() {
    fn writes(text: &str) -> bool {
        let words: Vec<_> = text
            .split(|c: char| c.is_whitespace() || c == '"')
            .collect();
        words.windows(2).any(|pair| {
            let table = pair[1].trim_start_matches("main.");
            let shared = [
                "test_files",
                "test_file_imports",
                "test_file_list_",
                "environment_walks",
            ];
            let write = match pair[0] {
                "INTO" | "UPDATE" => true,
                "FROM" => text.contains(&format!("DELETE FROM {}", pair[1])),
                _ => false,
            };
            write && shared.iter().any(|t| table.starts_with(t))
        })
    }
    fn sources(dir: &Path, skip: &Path, found: &mut Vec<String>) {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                if !path.ends_with("tests") && path != skip {
                    sources(&path, skip, found);
                }
            } else if writes(&std::fs::read_to_string(&path).unwrap_or_default()) {
                found.push(path.display().to_string());
            }
        }
    }
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let ours = src.join("inventory");
    let (mut inside, mut outside) = (vec![], vec![]);
    sources(&ours, Path::new(""), &mut inside);
    assert!(inside.len() >= 4, "{inside:?}");
    sources(&src, &ours, &mut outside);
    assert!(outside.is_empty(), "{outside:#?}");
}

/// The real writer: its idle maintenance keeps the proof, a failure ends it.
#[test]
fn the_mirror_outlives_a_pause_of_the_writer_and_not_a_rollback() {
    use crate::{
        journal::queue::Request,
        scratch::Scratch,
        writer::{Job, Priority, Writers},
    };
    use std::{fs, os::unix::fs::PermissionsExt, time::Duration};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let writers = Writers::open(&Scratch::initialize(&root).unwrap()).unwrap();
    let writer = writers.writer(squeal_store::StoreKind::Main);
    let inventory = Arc::new(listing("a", 5));
    let job = |fail: bool| {
        let inventory = inventory.clone();
        Request::new(Job::new("a", Priority::Reconcile, move |tx| {
            LOOKED.take();
            inventory.replace(tx)?;
            if fail {
                return Err(rusqlite::Error::InvalidQuery);
            }
            Ok(LOOKED.take().0)
        }))
        .wait(&writer)
    };
    assert_eq!(job(false).unwrap(), 5);
    assert_eq!(job(false).unwrap(), 0);
    let end = Instant::now() + Duration::from_secs(20);
    crate::poll::until(end, 20, || writer.stats().shrinks > 0);
    assert_eq!(job(false).unwrap(), 0, "after a checkpoint");
    job(true).unwrap_err();
    assert_eq!(job(false).unwrap(), 0, "a rollback keeps the clock");
    writers.close().unwrap();
}
