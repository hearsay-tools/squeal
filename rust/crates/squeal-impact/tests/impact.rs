// Consolidated `squeal-impact` integration tests (row 032-283).
mod scenarios;
use rusqlite::{Connection, params};
use squeal_graph::barrel::is_barrel;
use squeal_impact::{Options, report};
use squeal_json::{Value, object, to_string};
use std::fs;

#[test]
fn a_barrel_requires_a_facade_with_a_value_dependency() {
    for source in [
        "export * from './x.js'; export type T = number;",
        "import './x.js'; export interface Y {}",
        "export {type T} from './x.js';",
        "import {type T} from './x.js';",
    ] {
        assert!(is_barrel(source, "a.ts"), "{source}");
    }
    for ext in ["ts", "mts", "cts", "js", "mjs", "cjs", "jsx", "tsx"] {
        for source in [
            "export * from './x'",
            "export { x } from './x'",
            "import './x'",
            "import {x} from './x'; export {x}",
        ] {
            assert!(is_barrel(source, &format!("a.{ext}")), "{ext}: {source}");
        }
    }
    for source in [
        "",
        "export type { T } from './x'",
        "import type {T} from './x'",
        "export * from './x'; init()",
        "import './x'; export const x = 1",
        "import './x'; @",
        "import('./x')",
    ] {
        assert!(!is_barrel(source, "a.ts"), "{source}");
    }
    assert!(!is_barrel("export * from './x'", "a.mtsx"));
}

struct Repo {
    root: tempfile::TempDir,
    id: String,
    db: Connection,
}

fn database(root: &std::path::Path, name: &str) -> Connection {
    let schema = include_str!("../../../../test/contracts/store/schema.sql");
    let sql = schema
        .split_once(&format!("-- database: {name}\n"))
        .unwrap()
        .1
        .split("-- database:")
        .next()
        .unwrap();
    let db = Connection::open(root.join(".git/squeal").join(name)).unwrap();
    db.execute_batch(sql).unwrap();
    db
}

// A single stored block, with the final bit set. Same raw deflate format as the daemon.
fn blob(json: &str) -> Vec<u8> {
    let n = u16::try_from(json.len()).unwrap();
    [
        &[1][..],
        &n.to_le_bytes(),
        &(!n).to_le_bytes(),
        json.as_bytes(),
    ]
    .concat()
}

impl Repo {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join(".git/squeal")).unwrap();
        let id = squeal_store::layout::worktree_id_for(root.path()).unwrap();
        let db = database(root.path(), "store.sqlite");
        Self { root, id, db }
    }
    fn config(&self, json: &str) {
        fs::write(self.root.path().join("squeal.config.json"), json).unwrap();
    }
    fn test(&self, path: &str, ms: i64, paths: &[&str]) {
        self.db
            .execute(
                "INSERT INTO main.test_file_keys VALUES (?, '', ?, ?, 1, NULL)",
                params![self.id, path, path],
            )
            .unwrap();
        self.db
            .execute(
                "INSERT INTO checks(kind,project,test_path,full_name,templated,first_seen_at)
             VALUES ('file','',?,'',0,1)",
                [path],
            )
            .unwrap();
        self.db
            .execute(
                "INSERT INTO results VALUES
             (last_insert_rowid(),?,'pass',?,NULL,NULL,NULL,NULL,NULL,?,1,NULL,0,'run',1,1)",
                params![path, ms, self.id],
            )
            .unwrap();
        self.db.execute(
            "INSERT INTO test_files VALUES ('',?,?,1,'static imports plus declared inputs',10,?)",
            params![path,to_string(&Value::from(paths)),self.id],
        ).unwrap();
        for p in paths.iter().chain([&path]) {
            fs::write(self.root.path().join(p), "").unwrap();
        }
    }
    fn edits(&self, edits: &[&[&str]]) {
        self.db
            .execute(
                "INSERT INTO revisions VALUES ('other',0,0,'a',1,'start','[]')",
                [],
            )
            .unwrap();
        for (i, paths) in edits.iter().enumerate() {
            let changes = paths
                .iter()
                .map(|p| object! {"path"=>*p})
                .collect::<Vec<_>>();
            self.db
                .execute(
                    "INSERT INTO revisions VALUES ('other',?1,?1,'a',1,'watch',?2)",
                    params![i as i64 + 1, to_string(&changes.into())],
                )
                .unwrap();
        }
    }
    fn walk(&self, path: &str, imports: &str) {
        self.db
            .execute(
                "INSERT INTO test_file_imports VALUES ('',?1,?1,'env',?2,20)",
                params![path, blob(imports)],
            )
            .unwrap();
    }
    fn read(&self, args: &[&str]) -> Value {
        let options = Options::parse(args.iter().copied()).unwrap();
        report(self.root.path(), &options, "squeal").unwrap()
    }
}

#[test]
fn a_cut_must_remove_every_route_and_every_trigger_of_the_edit() {
    let r = Repo::new();
    r.test("t.ts", 10000, &["a.ts", "b.ts", "s.ts"]);
    r.test("u.ts", 3000, &["a.ts", "s.ts"]);
    r.walk(
        "t.ts",
        r#"[["t.ts",["a.ts"],["b.ts"]],["a.ts",["s.ts"],[]],["b.ts",["s.ts"],[]]]"#,
    );
    r.walk("u.ts", r#"[["u.ts",["a.ts"],[]],["a.ts",["s.ts"],[]]]"#);
    fs::write(r.root.path().join("a.ts"), "export * from './s'").unwrap();
    r.edits(&[
        &["s.ts"],
        &["s.ts", "s.ts"],
        &["s.ts", "u.ts"],
        &["missing"],
    ]);
    let report = r.read(&["--json"]);
    assert_eq!(report["window"]["edits"], 3);
    assert_eq!(report["totalCuts"], 3);
    assert_eq!(report["cuts"][2]["barrel"], Value::Bool(true));
    let one = r.read(&["--cut=a.ts:s.ts"]);
    assert_eq!(
        to_string(&one["simulation"]["saved"]),
        r#"{"windowSeconds":6,"editMomentSeconds":6}"#
    );
    let both = r.read(&["--cut=a.ts", "--cut", "b.ts:s.ts"]);
    assert_eq!(
        to_string(&both["simulation"]["saved"]["windowSeconds"]),
        "36"
    );
}

#[test]
fn mixed_coverage_uses_newest_stored_record_and_preserves_uncertainty() {
    let r = Repo::new();
    r.test("t", 1000, &["a.ts", "b.ts", "c.ts"]);
    r.test("u", 2000, &["a.ts", "b.ts", "c.ts"]);
    r.db.execute(
        "UPDATE main.test_file_keys SET key='new' WHERE path='u'",
        [],
    )
    .unwrap();
    let db = database(r.root.path(), "code.sqlite");
    let record = blob(
        r#"{"v":1,"sources":[{"path":"a.ts","functions":[[1,0,1,20,1],[1,0,2,2,1]],"lines":"Aw=="},{"path":"b.ts","functions":[[1,0,2,2,1]],"lines":"Aw=="}],"unread":[]}"#,
    );
    for key in ["t", "u"] {
        db.execute(
            "INSERT INTO coverage VALUES (?,4,?,50)",
            params![key, record],
        )
        .unwrap();
    }
    db.execute(
        "INSERT INTO files VALUES (?, 'b.ts','x','typescript',1,1,1,0)",
        [&r.id],
    )
    .unwrap();
    db.execute(
        "INSERT INTO counts VALUES ('x','typescript',1,'[]','[]',1)",
        [],
    )
    .unwrap();
    let report = r.read(&["--json"]);
    assert_eq!(report["coverageSource"], "mixed");
    assert_eq!(report["stale"]["coverage"]["testFiles"], 1);
    assert_eq!(to_string(&report["files"][0]["coverage"]["called"]), "3");
    assert_eq!(
        to_string(&report["files"][1]["coverage"]["loadedOnly"]),
        "1"
    );
    assert_eq!(to_string(&report["files"][1]["coverage"]["unknown"]), "2");
    assert_eq!(to_string(&report["files"][2]["coverage"]["notLoaded"]), "3");
    assert_eq!(report["proposals"][0]["noResult"][0], "u");
    r.config(r#"{"coverage":{"enabled":false}}"#);
    assert_eq!(r.read(&[])["stale"]["coverage"]["testFiles"], 2);
}
