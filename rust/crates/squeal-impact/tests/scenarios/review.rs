use super::*;

#[test]
fn symlinked_cwd_resolves_names_and_cuts_but_not_outside_paths() {
    let r = Repo::new();
    r.test("t", 1000, &["a.ts"]);
    let dir = tempfile::tempdir().unwrap();
    let link = dir.path().join("link");
    std::os::unix::fs::symlink(r.root.path(), &link).unwrap();
    let read = |args: &[&str]| {
        report(
            &link,
            &Options::parse(args.iter().copied()).unwrap(),
            "squeal",
        )
    };
    let args = ["a.ts", "--cut=a.ts:missing.ts"];
    let answer = read(&args).unwrap();
    assert_eq!(answer["v"], 3);
    assert_eq!(answer, r.read(&args));
    assert_eq!(
        read(&["../other"]).unwrap()["available"],
        Value::Bool(false)
    );
    assert!(
        read(&["--cut=../other"])
            .unwrap_err()
            .contains("outside the worktree")
    );
}

#[test]
fn lone_surrogate_in_closure_counts_even_when_absent() {
    let r = Repo::new();
    fs::create_dir(r.root.path().join("src")).unwrap();
    r.test("a.ts", 1125, &["src/x.ts", "setup.ts", "side.ts"]);
    r.walk("a.ts", "[]");
    r.db.execute(
        "INSERT INTO environment_walks VALUES ('','env','[\"setup.ts\",\"side.ts\"]','[]',?,1)",
        [blob("[]")],
    )
    .unwrap();
    r.db.execute(
        "UPDATE test_files SET closure_paths=?",
        [r#"["a.ts","a\ud800.js","src/x.ts"]"#],
    )
    .unwrap();
    let answer = r.read(&[]);
    assert_eq!(answer["absent"], 1);
    assert_eq!(answer["testFiles"][0]["sources"], 4);
}

#[test]
fn lone_surrogate_and_replacement_are_distinct_and_sort_by_code_unit() {
    let r = Repo::new();
    r.test("a.ts", 1125, &["a�.js", "a\u{e000}.js"]);
    r.db.execute(
        "UPDATE test_files SET closure_paths=?",
        [r#"["a.ts","a�.js","a\ue000.js","a\ud800.js"]"#],
    )
    .unwrap();
    let answer = r.read(&[]);
    let paths = list(&answer["files"])
        .iter()
        .map(|row| to_string(&row["path"]))
        .collect::<Vec<_>>();
    assert_eq!(paths, [r#""a\ud800.js""#, "\"a\u{e000}.js\"", "\"a�.js\""]);
}

#[test]
fn manual_stale_coverage_is_visible_before_closures_and_walks_are_promoted() {
    let r = Repo::new();
    r.config(r#"{"checks":[{"name":"nightly","runner":"vitest","tests":["b.ts"],"at":"manual"}]}"#);
    r.test("b.ts", 2250, &["x.ts"]);
    r.test("c.ts", 3375, &["x.ts"]);
    r.walk("b.ts", r#"[["b.ts",["x.ts"],[]]]"#);
    r.db.execute_batch(
        "UPDATE test_files SET updated_by='peer' WHERE path='b.ts';
        UPDATE main.test_file_keys SET key='other' WHERE path='b.ts'",
    )
    .unwrap();
    let code = database(r.root.path(), "code.sqlite");
    for key in ["b.ts", "c.ts"] {
        code.execute(
            "INSERT INTO coverage VALUES (?,4,?,50)",
            params![key, blob(r#"{"v":1,"sources":[],"unread":[]}"#)],
        )
        .unwrap();
    }
    let before = r.read(&[]);
    assert_eq!(before["coverageSource"], "mixed");
    assert_eq!(before["stale"]["closures"], 0);
    assert_eq!(before["stale"]["walks"], 0);
    assert_eq!(
        to_string(&before["stale"]["coverage"]),
        r#"{"testFiles":1,"oldestAt":50,"newestAt":50}"#
    );
    let after = r.read(&["--group=nightly=edit"]);
    assert_eq!(after["stale"]["closures"], 1);
    assert_eq!(after["stale"]["walks"], 1);
    assert_eq!(after["stale"]["coverage"], before["stale"]["coverage"]);
}

#[test]
fn walk_cut_and_coverage_keep_surrogate_identity() {
    let r = Repo::new();
    r.test("t", 1000, &["a�.js", "x.js"]);
    r.db.execute(
        "UPDATE test_files SET closure_paths=?",
        [r#"["t","a\ud800.js","a�.js","x.js"]"#],
    )
    .unwrap();
    r.walk(
        "t",
        r#"[["t",["a\ud800.js"],[]],["a\ud800.js",["x.js"],[]]]"#,
    );
    r.edits(&[&["x.js"]]);
    let code = database(r.root.path(), "code.sqlite");
    code.execute("INSERT INTO coverage VALUES ('t',4,?,50)", [blob(r#"{"v":1,"unread":["a�.js"],"sources":[{"path":"a\ud800.js","lines":"Aw==","functions":[[2,0,2,1,1]]}]}"#)]).unwrap();
    let answer = r.read(&[]);
    assert_eq!(answer["v"], 3);
    let node = list(&answer["cuts"])
        .iter()
        .find(|c| c["kind"] == "import-node")
        .unwrap();
    assert_eq!(to_string(&node["from"]), r#""a\ud800.js""#);
    assert_eq!(seconds(&node["savedEditSeconds"]), 1.);
    assert_eq!(saved(&r, &["--cut=a�.js"]), 0.);
    assert_eq!(seconds(&answer["files"][0]["coverage"]["called"]), 1.);
    assert_eq!(seconds(&answer["files"][1]["coverage"]["unknown"]), 1.);
}

#[test]
fn first_line_counts_require_the_exact_js_path() {
    for (path, count, unknown, loaded) in [
        (r"a\ud800.js", true, 1.125, 0.),
        (r"a\ud800.js", false, 1.125, 0.),
        ("a�.js", true, 0., 1.125),
    ] {
        let r = Repo::new();
        r.test("a.ts", 1125, &["a�.js"]);
        r.db.execute(
            "UPDATE test_files SET closure_paths=?",
            [r#"["a.ts","a\ud800.js","a�.js"]"#],
        )
        .unwrap();
        let code = database(r.root.path(), "code.sqlite");
        let source = r#"{"v":1,"sources":[{"path":"PATH","blob":"x","lines":"Aw==","covered":"","functions":[[1,0,2,1,1]]}],"unread":[]}"#.replace("PATH",path);
        code.execute(
            "INSERT INTO coverage VALUES ('a.ts',4,?,50)",
            [blob(&source)],
        )
        .unwrap();
        if count {
            code.execute(
                "INSERT INTO files VALUES (?,'a�.js','x','javascript',1,12,1,0)",
                [&r.id],
            )
            .unwrap();
            code.execute(
                "INSERT INTO counts VALUES ('x','javascript',1,'[]','[]',1)",
                [],
            )
            .unwrap();
        }
        let answer = r.read(&[]);
        let file = list(&answer["files"])
            .iter()
            .find(|f| to_string(&f["path"]) == format!("\"{path}\""))
            .unwrap();
        assert_eq!(
            seconds(&file["coverage"]["unknown"]),
            unknown,
            "{path}, count={count}"
        );
        assert_eq!(seconds(&file["coverage"]["loadedOnly"]), loaded);
    }
}
