//! Which names of the record become a folder, and what keeps them.
use super::*;
use crate::writer::Writers;
use rusqlite::Connection;
use std::fs;

fn trees(names: &[&str]) -> (tempfile::TempDir, Vec<PathBuf>) {
    let dir = tempfile::tempdir().unwrap();
    let roots: Vec<_> = names.iter().map(|name| dir.path().join(name)).collect();
    for root in &roots {
        fs::create_dir(root).unwrap();
    }
    (dir, roots)
}

fn folder(root: &Path, name: &str) {
    fs::create_dir_all(root.join(name)).unwrap();
}

fn short(roots: &[PathBuf], paths: &[&str]) -> Vec<String> {
    let mut paths: Vec<_> = paths.iter().map(|path| path.to_string()).collect();
    squeal_keys::js::sort_utf16(&mut paths);
    let raw = Family::Reads.encode(HashMap::from([("a.test.js".to_owned(), paths)]));
    let brief = brief(&raw, roots, &HashSet::new()).unwrap();
    let mut entries = Family::Reads.decode(&brief).unwrap();
    // As the daemon writes it, or the next merge would not take it.
    assert_eq!(Family::Reads.encode(entries.clone()), brief);
    entries.remove("a.test.js").unwrap()
}

#[test]
fn names_below_a_missing_folder_become_the_topmost_one() {
    let (_dir, roots) = trees(&["a"]);
    folder(&roots[0], "pkg/src/index");
    let names = [
        "pkg/src/index.js",
        "pkg/src/index.js/index.js",
        "pkg/src/index/index.js",
        "pkg/src/one/of/them.js",
        "pkg/tmp/r1/x/m.js",
        "pkg/tmp/r1/x/m.ts",
        "pkg/tmp/r2/x/m.js",
    ];
    let left = [
        "pkg/src/index.js",
        "pkg/src/index/index.js",
        "pkg/src/one/of/them.js",
        "pkg/tmp",
    ];
    assert_eq!(short(&roots, &names), left);
    assert_eq!(short(&roots, &left), left);
}

/// No key of any worktree moves: what becomes a name is missing in all of them.
#[test]
fn a_folder_that_one_worktree_has_stands_for_nothing() {
    let (_dir, roots) = trees(&["a", "b"]);
    folder(&roots[1], "tmp/r1");
    let names = [
        "tmp/r1/m.js",
        "tmp/r1/m.ts",
        "tmp/r2/x/m.js",
        "tmp/r2/x/m.ts",
    ];
    assert_eq!(short(&roots[..1], &names), ["tmp"]);
    assert_eq!(
        short(&roots, &names),
        ["tmp/r1/m.js", "tmp/r1/m.ts", "tmp/r2"]
    );
    fs::write(roots[0].join("tmp"), "a file").unwrap();
    assert_eq!(short(&roots, &names), names);
}

#[test]
fn what_nobody_can_say_is_missing_stays() {
    let (_dir, roots) = trees(&["a"]);
    folder(&roots[0], "real");
    std::os::unix::fs::symlink("real", roots[0].join("link")).unwrap();
    std::os::unix::fs::symlink("nowhere", roots[0].join("broken")).unwrap();
    fs::write(roots[0].join("file"), "").unwrap();
    let names = [
        "../out/1",
        "../out/2",
        "./",
        ".git/x/1",
        ".git/x/2",
        "broken/1",
        "broken/2",
        "file/1",
        "file/2",
        "link/x/1",
        "link/x/2",
        "node_modules/x/1",
        "node_modules/x/2",
        "none/",
        "none/x/",
    ];
    assert_eq!(short(&roots, &names), names);
}

#[test]
fn a_loaded_module_and_an_odd_text_stay() {
    let (_dir, roots) = trees(&["a"]);
    let raw = r#"{"a.test.js":["x/1.js","x/2.js","x/3.js"],"b.test.js":["y/\"1","y/2","y/3"]}"#;
    let kept = HashSet::from(["x/2.js".to_owned()]);
    let left = r#"{"a.test.js":["x","x/2.js"],"b.test.js":["y/\"1","y/2","y/3"]}"#;
    assert_eq!(brief(raw, &roots, &kept).unwrap(), left);
    for odd in ["[]", r#"{"a" :["x/1","x/2"]}"#, r#"{"a":["x/1","x/2"]}x"#] {
        assert_eq!(brief(odd, &roots, &kept), None);
    }
}

struct Store {
    root: PathBuf,
    _dir: tempfile::TempDir,
    scratch: Scratch,
    writers: Writers,
    db: Connection,
}

fn store(names: &str) -> Store {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap().join("repo");
    fs::create_dir(&root).unwrap();
    fs::set_permissions(&root, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let scratch = Scratch::initialize(&root).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let db = Connection::open(scratch.database(Main).unwrap()).unwrap();
    let sql =
        "INSERT INTO worktrees(id,root,common_dir,is_main,registered_at) VALUES ('w',?,'/c',1,1)";
    db.execute(sql, [root.to_str().unwrap()]).unwrap();
    let set = |key: &str, text: &str| {
        db.execute("INSERT INTO meta VALUES (?,?)", [key, text])
            .unwrap();
    };
    set("observed.app", names);
    set("observedModules.app", r#"{"a.test.js":["lib/2.js"]}"#);
    Store {
        root,
        _dir: dir,
        scratch,
        writers,
        db,
    }
}

impl Store {
    fn clean(&self) -> String {
        clean(&self.scratch, &self.writers.writer(Main)).unwrap();
        self.record()
    }
    fn record(&self) -> String {
        let sql = "SELECT value FROM meta WHERE key='observed.app'";
        self.db.query_row(sql, [], |r| r.get(0)).unwrap()
    }
    fn marked(&self) -> bool {
        let mut mark = self.db.prepare("SELECT 1 FROM meta WHERE key=?").unwrap();
        mark.exists([MARK]).unwrap()
    }
}

#[test]
fn a_store_is_looked_at_once() {
    let names = r#"{"a.test.js":["lib/1.js","lib/2.js","lib/3.js","tmp/1/m.js","tmp/2/m.js"]}"#;
    let s = store(names);
    assert_eq!(s.clean(), r#"{"a.test.js":["lib","lib/2.js","tmp"]}"#);
    assert!(s.marked());
    s.db.execute("UPDATE meta SET value=? WHERE key='observed.app'", [names])
        .unwrap();
    assert_eq!(s.clean(), names);
}

/// Each record is one write, and the mark comes last.
#[test]
fn a_start_that_ended_in_between_goes_on_at_the_next_one() {
    let s = store(r#"{"a.test.js":["tmp/1/m.js","tmp/2/m.js"]}"#);
    let short = r#"{"a.test.js":["tmp"]}"#;
    assert_eq!(s.clean(), short);
    let sql = "DELETE FROM meta WHERE key=?";
    s.db.execute(sql, [MARK]).unwrap();
    let web =
        r#"INSERT INTO meta VALUES ('observed.web','{"b.test.js":["tmp/3/m.js","tmp/4/m.js"]}')"#;
    s.db.execute(web, []).unwrap();
    assert_eq!(s.clean(), short);
    let sql = "SELECT value FROM meta WHERE key='observed.web'";
    let web: String = s.db.query_row(sql, [], |r| r.get(0)).unwrap();
    assert_eq!(web, r#"{"b.test.js":["tmp"]}"#);
    assert!(s.marked());
}

#[test]
fn a_record_with_few_such_names_stays() {
    let many: Vec<_> = (100..200).map(|n| format!(r#""src/{n}.js""#)).collect();
    let names = format!(
        r#"{{"a.test.js":[{},"tmp/1/m.js","tmp/2/m.js"]}}"#,
        many.join(",")
    );
    let s = store(&names);
    folder(&s.root, "src");
    assert_eq!(s.clean(), names);
    assert!(s.marked());
}

/// A worktree can be on a disk that is not there now.
#[test]
fn without_a_worktree_nothing_is_missing() {
    let names = r#"{"a.test.js":["tmp/1/m.js","tmp/2/m.js"]}"#;
    let s = store(names);
    s.db.execute("UPDATE worktrees SET root=root||'/gone'", [])
        .unwrap();
    assert_eq!(s.clean(), names);
    assert!(!s.marked());
}
