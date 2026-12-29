//! 032-1129. Lint is evidence beside a test verdict, never its cause.
use super::*;

#[test]
fn a_named_wait_shows_only_the_requested_files_lint() {
    let eslint =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules/eslint");
    if !eslint.exists() {
        return;
    }
    let r = Repo::new();
    let put = |path: &str, text: &str| fs::write(r.root.join(path), text).unwrap();
    std::os::unix::fs::symlink(
        eslint.canonicalize().unwrap(),
        r.root.join("node_modules/eslint"),
    )
    .unwrap();
    put(".gitignore", "node_modules/\n");
    put("package.json", "{}");
    put(
        "eslint.config.mjs",
        "export default [{rules:{'no-debugger':'error'}}];",
    );
    put(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"lint":{"enabled":true,"tools":["eslint"],"include":["**/*.mjs"]},"coverage":{"enabled":false}}"#,
    );
    put(
        "x.test.mjs",
        "import test from 'node:test'; debugger; test('pass',()=>{});",
    );
    put("outside.mjs", "debugger;");
    let mut child = r.start();
    r.run(&["run", "lint", "--wait", "20000"], 1);
    let answer = r.status(&["x.test.mjs", "--wait", "15000"], 0);
    let lint = &answer["wait"]["lint"];
    assert_eq!(lint["failing"].as_i64(), Some(1), "{lint}");
    assert_eq!(lint["done"].as_i64(), Some(1));
    assert_eq!(lint["files"][0]["path"], "x.test.mjs");
    assert_eq!(lint["files"][0]["findings"].as_i64(), Some(1));
    assert_eq!(answer["wait"]["result"], "pass");
    assert_eq!(answer["selection"]["lint"], *lint);
    assert!(
        r.status(&["x.test.mjs"], 0)["selection"]
            .get("lint")
            .is_none()
    );
    assert_eq!(
        r.status(&[".", "--wait=5000"], 0)["selection"]["lint"]["failing"].as_i64(),
        Some(2)
    );
    let text = r.run(&["status", "x.test.mjs", "--wait=5000"], 0);
    assert!(
        text.contains("Lint of the named files: 1 check, 1 linted, 1 with findings;"),
        "{text}"
    );
    assert!(text.contains("  x.test.mjs (eslint): 1 finding"), "{text}");
    // A lagging lint cursor holds a wait even on unchanged bytes, but
    // cannot make the test pass late or count old findings as current.
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/lint.sqlite")).unwrap();
    let affected=db.execute("UPDATE meta SET value=json_set(value, '$.revision', -1) WHERE key LIKE 'lint-cursor:%'",[]).unwrap();
    assert!(affected > 0);
    let delayed = r.status(&["x.test.mjs", "--wait=900"], 0);
    assert_eq!(delayed["wait"]["result"], "pass");
    assert!(
        delayed["wait"]["waitedMs"].as_i64().unwrap() >= 500,
        "{delayed}"
    );
    assert_eq!(delayed["wait"]["lint"]["files"][0]["waits"], "keying");
    db.execute(
        "UPDATE meta SET value=json_set(value, '$.revision', 0) WHERE key LIKE 'lint-cursor:%'",
        [],
    )
    .unwrap();
    drop(db);
    r.stop();
    assert!(child.wait().unwrap().success());
    put(
        "x.test.mjs",
        "import test from 'node:test';test('pass',()=>{});",
    );
    let stopped = r.status(&["x.test.mjs", "--wait=200"], 3);
    let pending = &stopped["selection"]["lint"];
    assert_eq!(pending["failing"].as_i64(), Some(0));
    assert_eq!(pending["files"][0]["waits"], "keying");
    assert!(pending["files"][0].get("findings").is_none());
    assert!(
        pending["files"][0]["reason"]
            .as_str()
            .unwrap()
            .contains("other bytes")
    );
    let db = r.root.join(".git/squeal/lint.sqlite");
    fs::rename(&db, db.with_extension("saved")).unwrap();
    let missing = r.status(&["x.test.mjs", "--wait=200"], 3);
    assert_eq!(
        missing["wait"]["lint"]["unavailable"],
        "no daemon has made the lint store yet"
    );
    assert!(!db.exists());
    put("squeal.config.json", r#"{"lint":{"enabled":false}}"#);
    assert!(
        r.status(&["x.test.mjs", "--wait=200"], 3)["selection"]
            .get("lint")
            .is_none()
    );
}
