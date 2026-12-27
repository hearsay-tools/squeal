//! Throwaway row 584 fixture. Real disposable service, scripted SSH runner.
use super::*;
use squeal_json::{Value, array, object, to_string};
use squeal_store::repos::TestFileRef;

// beta.37 keeps these settings inline in live_with; later bases name them.
fn runner_settings(s: &mut crate::socket::Settings) {
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&s.node, None).unwrap(),
    );
    fs::create_dir(s.root.join("node_modules")).unwrap();
}

// Seeding the large store takes longer on the pre-optimization bases.
// This does not change BUDGET, the 1.8 s limit of every measured hook.
fn wait(done: impl FnMut() -> bool) {
    crate::poll::until(Instant::now() + Duration::from_secs(120), 20, done);
}

fn remote_pair() -> Pair {
    let mut f = Fixture::new();
    runner_settings(&mut f.settings);
    let root = f.settings.root.clone();
    let home = f.settings.home.clone();
    let cfg = object! {"checks"=>array![object!{"name"=>"suite","runner"=>"nodeTest","at"=>"edit"}],"nodeTest"=>array![object!{"name"=>"app","include"=>array!["**/*.test.mjs"]}],"runner"=>object!{"tierSize"=>1,"backlogTierSize"=>1},"baseline"=>object!{"onStart"=>"lookup-only"},"coverage"=>object!{"enabled"=>false},"complexity"=>object!{"enabled"=>false},"lint"=>object!{"enabled"=>false}};
    fs::write(root.join("squeal.config.json"), to_string(&cfg)).unwrap();
    let mut files = vec!["x.test.mjs".to_string()];
    for n in 0..24 {
        files.push(format!("z{n:02}.test.mjs"));
    }
    for file in &files {
        fs::write(root.join(file), PASS).unwrap();
    }
    let mut code = fs::read_to_string(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../squeal-engine/tests/assembly/remote/peer.cjs"
    ))
    .unwrap();
    let wide = true;
    if wide {
        code=code.replace("    results,", r#"    results: results.flatMap(r=>r.check.testPath==="x.test.mjs"?[r]:Array.from({length:1900},(_,i)=>({...r,check:{...r.check,fullName:"works"+i}}))),"#);
    }
    fs::write(home.join("peer.cjs"), code).unwrap();
    fs::write(
        home.join("peer.json"),
        to_string(&object! {"files"=>Value::from(files),"trace"=>true}),
    )
    .unwrap();
    fs::create_dir_all(home.join(".config/squeal")).unwrap();
    let pools = object! {"repositories"=>object!{root.to_str().unwrap()=>object!{"target"=>"fake","start"=>"eager","runners"=>"all","lanes"=>"all","planning"=>"remote","environmentMode"=>"remote-key","whenLost"=>"not-run","diskCheck"=>object!{"enabled"=>false}}}};
    fs::write(home.join(".config/squeal/pools.json"), to_string(&pools)).unwrap();
    let ssh = home.join("ssh");
    fs::write(&ssh,r#"#!/bin/sh
set -eu
cd "$HOME"
for cmd; do :; done
case "$cmd" in *" runner-host "*) exec node peer.cjs;; *) PATH="$PATH:/bin:/usr/bin" exec sh -c "$cmd";; esac
"#).unwrap();
    fs::set_permissions(&ssh, fs::Permissions::from_mode(0o755)).unwrap();
    f.settings.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(
            &ssh,
            f.settings
                .env
                .get(std::ffi::OsStr::new("PATH"))
                .map(|v| v.as_os_str()),
        )
        .unwrap(),
    );
    let id = f.register();
    let git = "/usr/bin/git".into();
    let peer = root.clone();
    let peer_id = id.clone();
    let p = Pair {
        f,
        id,
        git,
        peer,
        peer_id,
    };
    wait(|| {
        p.f.service
            .registry
            .lock()
            .unwrap()
            .active(&root, &p.id, end())
            .unwrap()
            .handle
            .last()
            .is_ok_and(|v| v.ready)
    });
    p
}
fn sql_i(p: &Pair, sql: &str) -> i64 {
    writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
        tx.query_row(sql, [], |r| r.get(0))
    })
    .unwrap()
}
fn ask(p: &Pair, files: Vec<TestFileRef>) {
    wait(|| {
        p.f.service
            .dispatch(
                Request::Run {
                    root: p.f.settings.root.clone(),
                    registration: p.id.clone(),
                    files: files.clone(),
                    promote_ms: 5000,
                },
                end(),
            )
            .is_ok()
    });
}
fn target(p: &Pair, fail: bool, n: usize) {
    let home = &p.f.settings.home;
    fs::write(home.join("fails"), if fail { "x.test.mjs" } else { "" }).unwrap();
    fs::write(p.f.settings.root.join("x.test.mjs"), format!("{PASS}//{n}")).unwrap();
    p.f.service
        .dispatch(
            Request::Refresh {
                root: p.f.settings.root.clone(),
                registration: p.id.clone(),
                files: true,
            },
            end(),
        )
        .unwrap();
    let outcome = if fail { "fail" } else { "pass" };
    ask(p, vec![TestFileRef::new("app", "x.test.mjs")]);
    wait(|| {
        sql_i(
            p,
            &format!(
                "SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id WHERE test_path='x.test.mjs' AND kind='test' AND outcome='{outcome}' AND validity='current'"
            ),
        ) == 1
    });
}
#[test]
#[ignore = "row 584 red fixture; paired Node executables required"]
fn row584_remote_completion_train() {
    let p = remote_pair();
    target(&p, false, 0);
    if true {
        ask(
            &p,
            (0..24)
                .map(|n| TestFileRef::new("app", format!("z{n:02}.test.mjs")))
                .collect(),
        );
        wait(|| {
            sql_i(
                &p,
                "SELECT count(*) FROM known_states s JOIN checks c ON c.id=s.check_id WHERE kind='file' AND validity='current'",
            ) == 25
        });
    }
    let hook = p.start();
    let reply = call(&p.f, &p.id, hook.clone()).unwrap();
    if let Reply::Answer {
        report: Some(r), ..
    } = reply
    {
        vote(&p.f, &p.id, &hook, r, true)
    } else {
        panic!("no registration")
    };
    target(&p, true, 1);
    assert!(news(p.batch()).unwrap().contains("PASS -> FAIL"));
    for n in 0..24 {
        fs::write(
            p.f.settings.home.join(format!("hold-run-z{n:02}.test.mjs")),
            "",
        )
        .unwrap();
    }
    if true {
        for n in 0..24 {
            fs::write(
                p.f.settings.root.join(format!("z{n:02}.test.mjs")),
                format!("{PASS}//edit"),
            )
            .unwrap();
        }
    }
    target(&p, false, 2);
    let files = (0..24)
        .map(|n| TestFileRef::new("app", format!("z{n:02}.test.mjs")))
        .collect();
    ask(&p, files);
    let mut spoken = 0;
    let mut silent = 0;
    let mut refused = 0;
    for n in 0..24 {
        let before = sql_i(&p, "SELECT count(*) FROM runs WHERE ended_at IS NOT NULL");
        fs::remove_file(p.f.settings.home.join(format!("hold-run-z{n:02}.test.mjs"))).unwrap();
        let hook = after_a_tool(false);
        let began = Instant::now();
        let request = Request::Hook {
            root: p.f.settings.root.clone(),
            registration: p.id.clone(),
            hook: hook.clone(),
        };
        let r = p.f.service.dispatch(request, began + BUDGET);
        match r {
            Ok(v) => {
                let reply = Reply::decode(&v).unwrap();
                let report = if let Reply::Answer { report, .. } = &reply {
                    report.clone()
                } else {
                    None
                };
                let text = news(reply);
                if text.as_ref().is_some_and(|s| s.contains("FAIL -> PASS")) {
                    spoken += 1;
                } else {
                    silent += 1;
                }
                if let Some(r) = report {
                    vote(&p.f, &p.id, &hook, r, false);
                }
            }
            Err(_) => refused += 1,
        };
        wait(|| sql_i(&p, "SELECT count(*) FROM runs WHERE ended_at IS NOT NULL") > before);
        eprintln!(
            "ROW584 completion={n} spoken={spoken} silent={silent} refused={refused} hook_ms={}",
            began.elapsed().as_millis()
        );
    }
    eprintln!("ROW584 TRAIN spoken={spoken} silent={silent} refused={refused}");
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    p.silent();
    assert_eq!(
        spoken, 24,
        "unrelated completions must not withhold the saved, current fix: silent={silent}, refused={refused}"
    );
}
