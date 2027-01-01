//! What the shared record of reads loses, and what keeps a name in it.
use super::super::super::faults::Fixture;
use super::super::tests::open;
use super::*;
use rusqlite::Connection;
use std::fs;

/// `[path, static, dynamic]` of each module, as a listing packs it.
fn walk(db: &Connection, path: &str, key: &str, modules: &[&str]) {
    let rows = modules.iter().map(|m| format!(r#"["{m}",[],[]]"#));
    let graph = format!("[{}]", rows.collect::<Vec<_>>().join(","));
    let packed = miniz_oxide::deflate::compress_to_vec(graph.as_bytes(), 6);
    let sql = "INSERT INTO test_file_imports VALUES ('app.ui',?,?,'e',?,1)";
    db.execute(sql, (path, key, packed)).unwrap();
}

fn keyed(db: &Connection, worktree: &str, path: &str, key: Option<&str>) {
    let sql = "INSERT INTO main.test_file_keys(worktree_id,project,path,key,revision)
        VALUES (?,'app.ui',?,?,1)";
    db.execute(sql, (worktree, path, key)).unwrap();
}

fn record(db: &Connection) -> String {
    let sql = "SELECT value FROM meta WHERE key='observed.app.ui'";
    db.query_row(sql, [], |r| r.get(0)).unwrap()
}

fn store(db: &Connection, text: &str) {
    let sql = "INSERT INTO meta VALUES ('observed.app.ui',?)
        ON CONFLICT(key) DO UPDATE SET value=excluded.value";
    db.execute(sql, [text]).unwrap();
}

/// Two worktrees that are there, and one whose folder is gone.
fn filled(roots: &Path) -> Fixture {
    let f = Fixture::new();
    let db = open(&f, Main);
    for name in ["a", "b", "gone"] {
        let root = roots.join(name);
        if name != "gone" {
            fs::create_dir(&root).unwrap();
        }
        let sql = "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at)
            VALUES (?,?,'/c',0,1)";
        db.execute(sql, (name, root.to_str().unwrap())).unwrap();
    }
    f
}

const ALL: &str = concat!(
    r#"{"none.test.js":["none.js"],"#,
    r#""one.test.js":["a\"b.js","both.js","data.json","link/in.js","mine.js","src/"],"#,
    r#""open.test.js":["open.js"],"two.test.js":["two.js"]}"#
);

#[test]
fn a_name_goes_if_the_walk_of_every_key_has_it() {
    let roots = tempfile::tempdir().unwrap();
    let f = filled(roots.path());
    let db = open(&f, Main);
    std::os::unix::fs::symlink(".", roots.path().join("b/link")).unwrap();
    walk(
        &db,
        "one.test.js",
        "k1",
        &["both.js", "mine.js", "link/in.js", "a\\\"b.js"],
    );
    walk(
        &db,
        "one.test.js",
        "k2",
        &["both.js", "link/in.js", "a\\\"b.js"],
    );
    keyed(&db, "a", "one.test.js", Some("k1"));
    keyed(&db, "b", "one.test.js", Some("k2"));
    // No walk says what it has, here and for the last one in one of two.
    keyed(&db, "a", "none.test.js", Some("k"));
    walk(&db, "open.test.js", "k", &["open.js"]);
    keyed(&db, "a", "open.test.js", Some("k"));
    keyed(&db, "b", "open.test.js", Some("another"));
    // A worktree without a key, and one that is not there, keep nothing.
    walk(&db, "two.test.js", "k", &["two.js"]);
    keyed(&db, "a", "two.test.js", Some("k"));
    keyed(&db, "b", "two.test.js", None);
    keyed(&db, "gone", "two.test.js", Some("other"));
    store(&db, ALL);
    let mut cleaner = Cleaner::new(&f.service);
    for _ in 0..2 {
        cleaner.brief().unwrap();
        let left = ALL.replace(r#""both.js","#, "").replace(r#""two.js""#, "");
        assert_eq!(record(&db), left);
    }
}

#[test]
fn a_record_that_grew_meanwhile_is_read_again() {
    let roots = tempfile::tempdir().unwrap();
    let f = filled(roots.path());
    let db = open(&f, Main);
    walk(&db, "one.test.js", "k", &["a.js", "b.js"]);
    keyed(&db, "a", "one.test.js", Some("k"));
    let mut cleaner = Cleaner::new(&f.service);
    let walked = cleaner.walked("app.ui").unwrap();
    store(&db, r#"{"one.test.js":["a.js","b.js","c.js"]}"#);
    assert!(cleaner.shorten("app.ui", &walked).unwrap().is_some());
    assert_eq!(record(&db), r#"{"one.test.js":["c.js"]}"#);
    // Any other text than the one that was read stays.
    store(&db, r#"{"one.test.js":["a.js","c.js"]}"#);
    let (key, other) = (
        "observed.app.ui",
        r#"{"one.test.js":["a.js","c.js","d.js"]}"#,
    );
    let read = |db: &Connection| {
        let tx = db.unchecked_transaction().unwrap();
        seen(&tx, key).unwrap()
    };
    let before = read(&db);
    store(&db, other);
    assert!(read(&db) != before);
    // A text that no release writes is not touched either.
    for odd in [
        r#"{"one.test.js" :["a.js"]}"#,
        r#"{"one.test.js":["a.js"]}x"#,
        "[]",
    ] {
        store(&db, odd);
        cleaner.shorten("app.ui", &walked).unwrap();
        assert_eq!(record(&db), odd);
    }
}
