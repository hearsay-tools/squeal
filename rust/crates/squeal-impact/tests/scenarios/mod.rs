//! Each scenario exercises the public report path against the frozen schema.
mod review;
use super::*;

fn list(v: &Value) -> &[Value] {
    v.as_array().unwrap()
}
fn seconds(v: &Value) -> f64 {
    to_string(v).parse().unwrap()
}
fn saved(r: &Repo, args: &[&str]) -> f64 {
    seconds(&r.read(args)["simulation"]["saved"]["windowSeconds"])
}

#[test]
fn no_walk_and_older_code_store_are_not_migrated() {
    let r = Repo::new();
    r.test("t", 1200, &["a.ts"]);
    r.edits(&[&["a.ts"]]);
    r.config(r#"{"inputs":["*.ts"]}"#);
    r.db.execute_batch("DROP TABLE test_file_imports; DROP TABLE environment_walks;")
        .unwrap();
    let main = r.root.path().join(".git/squeal/store.sqlite");
    let code = main.with_file_name("code.sqlite");
    let before = fs::read(&main).unwrap();
    let report = r.read(&["--without-input=*.ts", "a.ts"]);
    assert_eq!(report["edges"], Value::Bool(false));
    assert_eq!(
        to_string(&report["named"][0]["tests"][0]["mechanisms"]),
        r#"["declared","import"]"#
    );
    assert_eq!(seconds(&report["simulation"]["saved"]["windowSeconds"]), 0.);
    assert!(!code.exists());
    let db = database(r.root.path(), "code.sqlite");
    db.execute_batch("PRAGMA user_version=0").unwrap();
    drop(db);
    let old = fs::read(&code).unwrap();
    assert_eq!(report, r.read(&["--without-input=*.ts", "a.ts"]));
    assert_eq!(fs::read(&code).unwrap(), old);
    fs::write(&code, "unreadable").unwrap();
    assert_eq!(r.read(&[])["coverageSource"], "none");
    assert_eq!(fs::read(&main).unwrap(), before);
}

#[test]
fn negatives_do_not_erase_another_rule_or_an_observed_route() {
    let r = Repo::new();
    r.test("t", 2000, &["a.json", "b.json", "c.json"]);
    r.test("u", 5000, &["a.json", "b.json", "c.json"]);
    r.config(r#"{"inputs":{"t":["*.json","!b.json","b.json"],"u":["*.json"]}}"#);
    r.db.execute(
        "INSERT INTO meta VALUES('observed.',?)",
        [r#"{"u":["a.json"]}"#],
    )
    .unwrap();
    r.db.execute(
        "INSERT INTO meta VALUES('observedDirect.',?)",
        [r#"{"t":["c.json"]}"#],
    )
    .unwrap();
    r.db.execute(
        "INSERT INTO meta VALUES('observedModules.',?)",
        [r#"{"u":["b.json"]}"#],
    )
    .unwrap();
    r.edits(&[&["a.json"], &["b.json"], &["c.json"]]);
    assert_eq!(saved(&r, &["--without-input=*.json"]), 12.);
    assert_eq!(saved(&r, &["--without-input=b.json"]), 2.);
    assert_eq!(
        saved(&r, &["--without-input=*.json", "--without-input=b.json"]),
        14.
    );
    let cuts = &r.read(&[])["cuts"];
    assert_eq!(cuts[0]["kind"], "declared-input");
    assert_eq!(to_string(&cuts[0]["tests"]), r#"["t","u"]"#);
    assert_eq!(seconds(&cuts[0]["savedPerEditSeconds"]), 4.);
}

#[test]
fn trust_peer_at_same_key_then_exact_walk_then_stale_proxy() {
    let r = Repo::new();
    r.test("t", 2000, &["peer.ts"]);
    r.db.execute_batch("UPDATE test_files SET updated_by='peer'; INSERT INTO main.test_file_keys VALUES ('peer','','t','t',1,NULL)").unwrap();
    r.walk("t", r#"[["t",["exact.ts"],[]]]"#);
    r.edits(&[&["exact.ts"], &["peer.ts"]]);
    fs::write(r.root.path().join("exact.ts"), "").unwrap();
    assert_eq!(r.read(&[])["files"][0]["path"], "peer.ts");
    r.db.execute_batch("DELETE FROM main.test_file_keys WHERE worktree_id='peer'")
        .unwrap();
    let report = r.read(&[]);
    assert_eq!(report["files"][0]["path"], "exact.ts");
    assert!(report["stale"].is_null());
    r.db.execute_batch("UPDATE main.test_file_keys SET key='new'")
        .unwrap();
    let stale = r.read(&[]);
    assert_eq!(stale["files"][0]["path"], "peer.ts");
    assert_eq!(
        to_string(&stale["stale"]),
        r#"{"closures":1,"walks":1,"oldestAt":10,"newestAt":20}"#
    );
    r.db.execute_batch("DELETE FROM test_files").unwrap();
    assert_eq!(r.read(&[])["stale"]["oldestAt"], 20);
    assert_eq!(saved(&r, &["--cut=t"]), 2.);
}

#[test]
fn only_promotion_uses_manual_stale_closures_even_if_no_automatic_result() {
    let r = Repo::new();
    r.test("t", 5000, &["a.ts"]);
    r.edits(&[&["a.ts"]]);
    r.config(r#"{"checks":[{"name":"nightly","runner":"vitest","tests":["t"],"at":"manual"}]}"#);
    r.db.execute_batch("UPDATE test_files SET updated_by='peer'")
        .unwrap();
    let report = r.read(&[]);
    assert_eq!(report["history"], Value::Bool(true));
    assert!(report["stale"].is_null());
    assert_eq!(report["suite"]["leftOut"], 1);
    assert_eq!(saved(&r, &["--group=nightly=edit"]), -5.);
    r.test("u", 2000, &["a.ts"]);
    r.db.execute_batch("DELETE FROM results WHERE key='u'")
        .unwrap();
    assert_eq!(r.read(&[])["proposals"][0]["kind"], "warmup");
    let moved = r.read(&["--group=nightly=stop"]);
    assert_eq!(moved["proposals"][0]["kind"], "seconds");
    assert_eq!(moved["stale"]["closures"], 1);
    assert_eq!(seconds(&moved["simulation"]["after"]["windowSeconds"]), 5.);
    assert_eq!(
        seconds(&moved["simulation"]["after"]["editMomentSeconds"]),
        0.
    );
}

#[test]
fn window_uses_union_but_sources_receive_only_their_own_reach() {
    let r = Repo::new();
    r.test("a", 1000, &["a.ts"]);
    r.test("b", 100000, &["b.ts"]);
    r.edits(&[&["a.ts", "b.ts"], &["ghost"]]);
    r.db.execute_batch(
        "INSERT INTO revisions VALUES ('other',3,3,'changed',1,'watch','[{\"path\":\"a.ts\"}]');
        INSERT INTO revisions VALUES ('other',4,4,'changed',1,'interval','[{\"path\":\"b.ts\"}]')",
    )
    .unwrap();
    let report = r.read(&[]);
    assert_eq!(report["window"]["edits"], 1);
    assert_eq!(seconds(&report["window"]["rerunSeconds"]), 101.);
    assert_eq!(seconds(&report["files"][1]["editSeconds"]), 1.);
    assert_eq!(seconds(&report["files"][0]["editShare"]), 100. / 101.);
    r.db.execute_batch("DELETE FROM results WHERE key='a'")
        .unwrap();
    assert_eq!(r.read(&[])["totalByEdits"], 1);
}

#[test]
fn setup_and_test_must_both_be_disconnected() {
    let r = Repo::new();
    r.test("t", 5000, &["s.ts"]);
    r.test("u", 2000, &[]);
    r.walk("t", r#"[["t",["s.ts"],[]]]"#);
    r.walk("u", "[]");
    r.db.execute("INSERT INTO environment_walks VALUES ('','env','[\"s.ts\",\"setup.ts\"]','[\"setup.ts\"]',?,1)",[blob(r#"[["setup.ts",["s.ts"],[]]]"#)]).unwrap();
    r.edits(&[&["s.ts"]]);
    assert_eq!(saved(&r, &["--cut=setup.ts:s.ts"]), 2.);
    assert_eq!(saved(&r, &["--cut=setup.ts", "--cut=t"]), 7.);
    let moved = r.read(&["--group=tests=pause"]);
    assert_eq!(
        seconds(&moved["simulation"]["saved"]["editMomentSeconds"]),
        7.
    );
    assert_eq!(seconds(&moved["simulation"]["saved"]["windowSeconds"]), 0.);
}

#[test]
fn pseudo_edits_rank_cuts_without_claiming_savings_and_pages_are_independent() {
    let r = Repo::new();
    for t in ["t", "u", "v"] {
        r.test(t, 2000, &["a.ts", "b.ts"]);
        r.walk(t, &format!(r#"[["{t}",["a.ts"],[]],["a.ts",["b.ts"],[]]]"#));
    }
    let report = r.read(&["--json"]);
    assert!(report["window"].is_null());
    assert_eq!(seconds(&report["cuts"][0]["savedEditSeconds"]), 0.);
    assert_eq!(seconds(&report["cuts"][0]["savedPerEditSeconds"]), 3.);
    let page = r.read(&["--limit=1", "--offset=1"]);
    for key in ["cuts", "files", "testFiles"] {
        assert_eq!(page[key][0], report[key][1]);
    }
    let named = r.read(&["b.ts", "--limit=1", "--offset=1"]);
    assert_eq!(named["totalCuts"], 0);
    assert_eq!(named["named"][0]["moreTests"], 1);
    assert_eq!(
        seconds(&named["named"][0]["cuts"][0]["savedPerEditSeconds"]),
        6.
    );
    let past = r.read(&["--offset=99", "b.ts"]);
    assert!(list(&past["named"][0]["tests"]).is_empty());
    assert_eq!(past["named"][0]["moreTests"], 0);
}

#[test]
fn shared_record_only_credits_parts_with_matching_stored_heads() {
    fn block(s: &str) -> Vec<u8> {
        let mut bytes = blob(s);
        bytes[0] = 0;
        bytes
    }
    let r = Repo::new();
    r.test("t", 1000, &["a.ts", "b.ts", "c.ts", "d.ts", "e.ts"]);
    let code = database(r.root.path(), "code.sqlite");
    let prefix = block(r#"{"v":1,"sources":[],"parts":"#);
    let tail = prefix.len();
    let mut manifest = [
        prefix,
        blob(
            r#"[0,4,1,-1,1,-1,1,-1],"unreadAt":[4],"unread":["a.ts","b.ts","c.ts","d.ts","e.ts"]}"#,
        ),
    ]
    .concat();
    code.execute("INSERT INTO coverage VALUES ('t',4,?,50)", [&manifest])
        .unwrap();
    let head = block(r#"{"path":"a.ts","#);
    let rest = block(r#""lines":"Aw==","functions":[[2,0,2,1,1]]}"#);
    let part = [head, rest].concat();
    // Valid a; wrong path b; malformed head c (whole source in one block);
    // missing d; explicitly unread e. None of b-e is evidence of a call.
    let malformed = block(r#"{"path":"c.ts","lines":"Aw==","functions":[[2,0,2,1,1]]}"#);
    for (id, bytes) in [(4, &part), (3, &part), (2, &malformed)] {
        code.execute(
            "INSERT INTO coverage_parts VALUES (?1,?1,?2,1)",
            params![id, bytes],
        )
        .unwrap();
    }
    let report = r.read(&[]);
    assert_eq!(report["coverageSource"], "current");
    assert_eq!(seconds(&report["files"][0]["coverage"]["called"]), 1.);
    for i in 1..5 {
        assert_eq!(
            seconds(&report["files"][i]["coverage"]["unknown"]),
            1.,
            "{i}"
        );
    }
    // Parts are deliberately non-final. The manifest itself must finish.
    manifest[tail] = 0;
    code.execute("UPDATE coverage SET record=?", [manifest])
        .unwrap();
    assert_eq!(r.read(&[])["coverageSource"], "none");
}

#[test]
fn stale_coverage_prefers_exact_project_then_only_an_unambiguous_path() {
    let r = Repo::new();
    r.test("t", 1000, &["a.ts"]);
    r.db.execute_batch("UPDATE main.test_file_keys SET key='new';
        INSERT INTO checks(kind,project,test_path,full_name,templated,first_seen_at)
            VALUES ('file','other','t','',0,1);
        INSERT INTO results VALUES (last_insert_rowid(),'other','pass',50,NULL,NULL,NULL,NULL,NULL,'other',1,NULL,0,'run',1,1)").unwrap();
    let db = database(r.root.path(), "code.sqlite");
    for (key, time) in [("t", 20), ("other", 80)] {
        db.execute(
            "INSERT INTO coverage VALUES (?,4,?,?)",
            params![key, blob(r#"{"v":1,"sources":[],"unread":[]}"#), time],
        )
        .unwrap();
    }
    assert_eq!(r.read(&[])["stale"]["coverage"]["oldestAt"], 20);
    db.execute_batch("DELETE FROM coverage WHERE result_key='t'")
        .unwrap();
    assert_eq!(r.read(&[])["stale"]["coverage"]["oldestAt"], 80);
    r.db.execute(
        "INSERT INTO main.test_file_keys VALUES (?, 'second','t','newer',1,NULL)",
        [&r.id],
    )
    .unwrap();
    assert_eq!(r.read(&[])["coverageSource"], "none");
}
