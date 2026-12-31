use super::*;

fn fixture() -> tempfile::TempDir {
    let tmp = tempfile::tempdir().unwrap();
    for sub in ["raw", "observe", "events", "graph"] {
        fs::create_dir(tmp.path().join(sub)).unwrap();
    }
    tmp
}

#[test]
fn vitest_keeps_completed_modules_and_shared_names_and_observations() {
    let dir = fixture();
    let root = dir.path();
    let abs = |name: &str| root.join(name).display().to_string();
    let file = abs("a.test.ts");
    let tests = array![
        object! {"id"=>"1","state"=>"passed","fullName"=>"test"},
        object! {"id"=>"2","state"=>"skipped","fullName"=>"test","location"=>object!{"line"=>3}}
    ];
    let project = object! {"name"=>"app","globalSetup"=>array![],"patterns"=>object!{"root"=>abs(""),"include"=>array!["**/*.test.ts","{ok,/private/file}"],"exclude"=>array!["node_modules"]},"config"=>object!{"sequence"=>object!{"seed"=>2},"snapshotOptions"=>object!{"updateSnapshot"=>"new"}}};
    let raw = object! {"state"=>"ended","vitest"=>"4","projects"=>array![project],"node"=>object!{},"unhandled"=>array![&file],"modules"=>array![object!{"project"=>"app","state"=>"passed","moduleId"=>&file,"tests"=>tests,"loaded"=>array![&file,abs("node_modules/foo")]},object!{"state"=>"pending","moduleId"=>abs("b")}],"coverage"=>object!{"on"=>true}};
    fs::write(root.join("raw/1.json"), to_string(&raw)).unwrap();
    fs::write(root.join("observe/1.ndjson"),to_string(&object!{"t"=>&file,"f"=>array![abs("src/a"),abs("output")],"a"=>array![abs("src/none")],"w"=>array![abs("output"),abs("src")]})).unwrap();
    let bodies = runs(root, root, &object! {}).unwrap();
    let b = &bodies[0];
    assert_eq!(
        b["projects"][0]["testPatterns"]["include"],
        array!["**/*.test.ts"]
    );
    assert_eq!(
        b["projects"][0]["testPatterns"]["unsupported"],
        Value::Bool(true)
    );
    let files = b["testFiles"].as_array().unwrap();
    assert_eq!(files.len(), 1);
    let f = &files[0];
    assert_eq!(f["outcome"], "fail");
    assert_eq!(f["sharedNames"], array!["test"]);
    assert_eq!(f["checks"][1]["fullName"], "test (line 3)");
    assert_eq!(f["noRecord"], "unmapped");
    assert_eq!(f["loaded"], array!["a.test.ts"]);
    assert_eq!(f["observed"]["paths"], array!["src/a", "src/none"]);
    assert_eq!(f["observed"]["written"], array!["src"]);
    assert_eq!(f["observed"]["rewritten"], array!["output"]);
}

/// 032-1270. The recorder says it, and the daemon has the same names as inputs.
#[test]
fn a_look_into_git_is_an_input_and_a_question_for_its_kind_is_said() {
    let dir = fixture();
    let root = dir.path();
    let abs = |name: &str| root.join(name).display().to_string();
    let names = ["config", "head", "kind", "commit", "never"];
    let git = || array![abs(".git")];
    let line = |name: &str, more: Value| {
        let mut line = object! {"t"=>abs(&format!("{name}.test.ts"))};
        for (k, v) in more.as_object().unwrap().iter() {
            set(&mut line, k.as_str().unwrap(), v.clone());
        }
        to_string(&line)
    };
    let lines = [
        // Only a name below it, as `readFileSync('.git/config')` leaves it.
        line(
            "config",
            object! {"g"=>git(),"k"=>array!["readFileSync .git/config"],"h"=>array!["ref: x"],"c"=>array!["1"]},
        ),
        line(
            "head",
            object! {"f"=>git(),"g"=>git(),"k"=>array!["readdirSync .git"],"h"=>array!["ref: x"]},
        ),
        line("kind", object! {"f"=>git()}),
        line(
            "commit",
            object! {"g"=>git(),"k"=>array!["readFileSync .git/refs/heads/x"],"e"=>array!["1"]},
        ),
        // The command that got the name may never look.
        line(
            "never",
            object! {"f"=>array![abs("a")],"g"=>git(),"k"=>array!["spawnSync .git"]},
        ),
    ];
    fs::write(root.join("observe/1.ndjson"), lines.join("\n")).unwrap();
    let module = |name: &str| {
        let file = abs(&format!("{name}.test.ts"));
        object! {"project"=>"app","state"=>"passed","moduleId"=>file,"tests"=>array![]}
    };
    let modules: Vec<Value> = names.iter().map(|name| module(name)).collect();
    let project = object! {"name"=>"app","globalSetup"=>array![],"config"=>object!{},
    "patterns"=>object!{"root"=>abs(""),"include"=>array![],"exclude"=>array![]}};
    let raw = object! {"state"=>"ended","vitest"=>"4","projects"=>array![project],"node"=>object!{},"unhandled"=>array![],"modules"=>modules};
    fs::write(root.join("raw/1.json"), to_string(&raw)).unwrap();
    let of = |name: &str| {
        let bodies = runs(root, root, &object! {}).unwrap();
        let files = bodies[0]["testFiles"].as_array().unwrap();
        let path = format!("{name}.test.ts");
        let file = files.iter().find(|f| f["path"] == path.as_str()).unwrap();
        (
            file["observed"]["paths"].clone(),
            file["observed"]["gitKind"].as_bool(),
        )
    };
    assert_eq!(of("config"), (array![".git/HEAD", ".git/config"], None));
    assert_eq!(of("head"), (array![".git", ".git/HEAD"], None));
    assert_eq!(of("kind"), (array![".git"], Some(true)));
    assert_eq!(
        of("commit"),
        (array![".git/HEAD", ".git/HEAD^{commit}"], None)
    );
    assert_eq!(of("never"), (array!["a"], None));
    // A linked worktree, where the question can be for the size of that file.
    fs::write(root.join(".git"), "gitdir: /elsewhere\n").unwrap();
    assert_eq!(of("kind"), (array![".git"], None));
}

#[test]
fn node_tests_need_reporter_summary_wrapper_and_module_graph() {
    let dir = fixture();
    let root = dir.path();
    let file = root.join("test.js").display().to_string();
    let info = object! {"file"=>&file,"ppid"=>1};
    let header = object! {"header"=>object!{"pid"=>1,"cwd"=>root.display().to_string(),"version"=>"v22","build"=>object!{},"execArgv"=>array!["--test-shard=2/3"],"nodeOptions"=>"--import file:///tmp/hook --require preload","hooks"=>array!["/tmp/hook"]}};
    fs::write(root.join("graph/2.json"), to_string(&info)).unwrap();
    let data = |name: &str, nesting: i64| object! {"file"=>&file,"name"=>name,"nesting"=>nesting};
    let events = [
        header,
        object! {"type"=>"test:pass","data"=>data("case",1)},
        object! {"type"=>"test:pass","data"=>data("parent",0)},
        object! {"type"=>"test:complete","data"=>data("test.js",0)},
        object! {"type"=>"test:summary","data"=>object!{"file"=>Value::Null}},
    ];
    let path = root.join("events/1.ndjson");
    let run = || runs(root, root, &object! {}).unwrap().remove(0);
    let write = |count: usize| {
        fs::write(
            &path,
            events[..count]
                .iter()
                .map(to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .unwrap()
    };
    write(4);
    assert_eq!(run()["header"]["end"], "crashed");
    write(5);
    assert_eq!(run()["testFiles"], array![]);
    fs::write(
        root.join("graph/2-2.ndjson"),
        to_string(&object! {"url"=>format!("file://{file}")}),
    )
    .unwrap();
    let b = run();
    assert_eq!(
        b["header"]["nodeTest"]["nodeOptions"],
        array!["--require", "preload"]
    );
    assert_eq!(b["header"]["shard"]["index"], 2);
    assert_eq!(b["testFiles"][0]["checks"][0]["fullName"], "parent > case");
}

#[test]
fn coverage_checks_stored_heads_and_reuses_equal_sources() {
    let mut data = vec![];
    for bytes in [
        r#"{"path":"x","#,
        r#""blob":"h","lines":3,"covered":"AA==","functions":[]}"#,
    ] {
        let n = bytes.len() as u16;
        data.push(0);
        data.extend(n.to_le_bytes());
        data.extend((!n).to_le_bytes());
        data.extend(bytes.as_bytes());
    }
    let part = |i: i64| object! {"at"=>i,"bytes"=>squeal_keys::digest::base64(&data)};
    let raw = object! {"record"=>object!{"paths"=>array!["x","y"],"unread"=>array![],"parts"=>array![part(0),part(1)]}};
    let mut table = coverage::Table::default();
    let mut file = object! {};
    table.file(&mut file, &raw);
    table.file(&mut file, &raw);
    assert_eq!(file["record"], 1);
    let table = table.records().unwrap();
    assert_eq!(table["sources"].as_array().unwrap().len(), 1);
    assert_eq!(
        table["records"][1],
        object! {"sources"=>array![0],"unread"=>array!["y"]}
    );
}

#[test]
fn a_refused_flag_or_a_missing_reporter_never_contributes_passes() {
    let dir = fixture();
    let root = dir.path();
    let header = object! {"pid"=>1,"cwd"=>root.display().to_string(),"version"=>"v26",
    "build"=>object!{},"execArgv"=>array!["--test"],"nodeOptions"=>"--test-name-pattern=only",
    "env"=>object!{"SET"=>"plaintext","MISSING"=>Value::Null}};
    let event = to_string(&object! {"header"=>header});
    fs::write(root.join("events/1.ndjson"), format!("{event}\n")).unwrap();
    let file = root.join("test.js").display().to_string();
    let info = object! {"file"=>file,"ppid"=>2,"cwd"=>root.display().to_string(),"version"=>"v26","build"=>object!{}};
    fs::write(root.join("graph/3.json"), to_string(&info)).unwrap();
    let bodies = runs(root, root, &object! {}).unwrap();
    assert_eq!(bodies.len(), 2);
    assert!(bodies.iter().all(|b| b["testFiles"] == array![]));
    assert_eq!(items(&bodies[0]["warnings"]).len(), 2);
    let node = &bodies[0]["header"]["nodeTest"];
    assert!(text(&node["noFiles"]).contains("--test-name-pattern from NODE_OPTIONS"));
    assert_eq!(node["env"]["MISSING"], Value::Null);
    assert!(!to_string(node).contains("plaintext"));
    assert!(text(&bodies[1]["header"]["nodeTest"]["noFiles"]).contains("no Squeal reporter"));
    fs::write(root.join("graph/2.reporter-failed"), "stream lost\nline").unwrap();
    let bodies = runs(root, root, &object! {}).unwrap();
    assert_eq!(bodies[1]["header"]["end"], "crashed");
    assert!(text(&bodies[0]["warnings"][1]).contains("stream lost"));
}

#[test]
fn graph_separates_preloads_direct_loads_and_written_ancestors() {
    let dir = fixture();
    let root = dir.path();
    let url = |name: &str| format!("file://{}/{name}", root.display());
    let records = |lines: Vec<Value>| lines.iter().map(to_string).collect::<Vec<_>>().join("\n");
    let main = records(vec![
        object! {"url"=>url("test.js")},
        object! {"url"=>url("src/a%20b.mjs?loader"),"parent"=>url("test.js")},
        object! {"url"=>url("src/pre.mjs"),"specifier"=>"preload"},
        object! {"url"=>url("src/config"),"parent"=>url("src/pre.mjs")},
        object! {"written"=>root.join("src").display().to_string()},
    ]);
    let child = records(vec![
        object! {"url"=>url("child.js")},
        object! {"url"=>url("node_modules/x") },
    ]);
    let (observed, first) = graph::closure(
        root,
        &root.join("test.js"),
        &[main, child],
        &HashSet::from(["preload"]),
    )
    .unwrap();
    assert_eq!(
        observed["paths"],
        array!["child.js", "src/a b.mjs", "test.js"]
    );
    assert_eq!(observed["written"], array!["src"]);
    assert_eq!(observed["direct"], array!["child.js"]);
    assert_eq!(first, vec!["src/config", "src/pre.mjs"]);
}

#[test]
fn unowned_errors_cancel_the_entire_vitest_run_and_redact_coverage_notes() {
    let dir = fixture();
    let root = dir.path();
    let module =
        object! {"state"=>"passed","moduleId"=>root.join("a.test.js").display().to_string()};
    let coverage = object! {"off"=>"failed","note"=>format!("\u{1b}[01mfile://{}/provider\u{1b}[0m",root.display())};
    let raw = object! {"state"=>"ended","vitest"=>"5","unhandled"=>array![Value::Null],"modules"=>array![module],"coverage"=>coverage};
    fs::write(root.join("raw/1.json"), to_string(&raw)).unwrap();
    fs::write(
        root.join("raw/2.json"),
        r#"{"state":"failed","reason":"no hook"}"#,
    )
    .unwrap();
    let bodies = runs(root, root, &object! {}).unwrap();
    let b = &bodies[0];
    assert_eq!(bodies.len(), 1);
    assert_eq!(b["testFiles"], array![]);
    assert_eq!(b["header"]["end"], "crashed");
    assert_eq!(b["header"]["coverage"]["note"], "provider");
    assert_eq!(
        b["warnings"],
        array!["Vitest process 2: could not record (no hook); no part"]
    );
}

#[test]
fn nested_duplicate_names_keep_every_code_unit() {
    let events = parse(
        r#"[
      {"type":"test:pass","data":{"name":"x\ud800","nesting":1,"line":7}},
      {"type":"test:pass","data":{"name":"x\ud800","nesting":1,"line":7}},
      {"type":"test:pass","data":{"name":"x\ud800","nesting":1,"line":7}},
      {"type":"test:pass","data":{"name":"suite\udc00","nesting":0,"details":{"type":"suite"}}},
      {"type":"test:complete","data":{"name":"a.js","nesting":0}}
    ]"#,
    )
    .unwrap();
    let file = report::file(
        Path::new("/"),
        Path::new("/a.js"),
        "a.js",
        events.as_array().unwrap(),
    )
    .unwrap();
    let names = items(&file["checks"])
        .iter()
        .map(|r| r["fullName"].clone())
        .collect::<Vec<_>>();
    assert_eq!(
        to_string(&names.into()),
        r#"["suite\udc00 > x\ud800","suite\udc00 > x\ud800 (line 7)","suite\udc00 > x\ud800 (line 7, 2)"]"#
    );
}

#[test]
fn folder_inputs_follow_the_asking_process_and_preload() {
    let dir = fixture();
    let root = dir.path();
    let url = |name: &str| format!("file://{}/{name}", root.display());
    for folder in ["box", "plain", "pre"] {
        fs::create_dir(root.join(folder)).unwrap();
    }
    let main = [
        object! {"url"=>url("test.js")},
        object! {"url"=>url("plain.js"),"parent"=>url("test.js"),"specifier"=>"./plain"},
        object! {"url"=>url("pre/index.js"),"parent"=>url("setup.js"),"specifier"=>"./pre/","preload"=>true},
    ].iter().map(to_string).collect::<Vec<_>>().join("\n");
    let child =
        object! {"url"=>url("box/index.js"),"specifier"=>root.join("box").display().to_string()};
    let (observed, first) = graph::closure(
        root,
        &root.join("test.js"),
        &[main, to_string(&child)],
        &HashSet::new(),
    )
    .unwrap();
    assert_eq!(
        observed["direct"],
        array![
            "box.js",
            "box.json",
            "box.node",
            "box/index.js",
            "box/package.json"
        ]
    );
    assert_eq!(first, vec!["pre/index.js", "pre/package.json"]);
    assert!(!to_string(&observed).contains("plain/package.json"));
}
