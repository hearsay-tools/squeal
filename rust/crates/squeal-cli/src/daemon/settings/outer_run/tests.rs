use super::*;

fn left(vars: &[(&str, &str)]) -> Vec<String> {
    let mut vars = vars.iter().map(|(k, v)| (k.into(), v.into())).collect();
    leave(&mut vars);
    let text = |s: &OsString| s.to_str().unwrap().to_owned();
    vars.iter()
        .map(|(k, v)| format!("{}={}", text(k), text(v)))
        .collect()
}

const OBSERVE: &str = "--import file:///p/dist/observe/recorder.cjs";
const GRAPH: &str = "--import=file:///p/dist/node-test/recorder.cjs";

#[test]
fn nothing_of_a_run_stays() {
    for key in ADDED {
        assert_eq!(left(&[("HOME", "/h"), (key, "x")]), ["HOME=/h"], "{key}");
    }
    for key in RUNNERS {
        let run = [(*key, "1"), ("NODE_ENV", "test"), ("SQUEAL_OBSERVE", "{}")];
        assert_eq!(left(&run), ["NODE_ENV=test"], "{key}");
    }
    assert!(left(&[("NODE_OPTIONS", &format!("{GRAPH} {OBSERVE}"))]).is_empty());
    let dir = "/tmp/squeal-coverage-x1/cov-0";
    let own = [
        ("NODE_V8_COVERAGE", dir),
        ("SQUEAL_NODE_TEST_COVERAGE", dir),
    ];
    assert!(left(&own).is_empty());
    assert!(left(&[("NODE_V8_COVERAGE", &format!("{dir}/children"))]).is_empty());
}

#[test]
fn what_the_user_set_stays() {
    let user = [
        ("JEST_WORKER_ID", "1"),
        (
            "NODE_OPTIONS",
            "--import  \"/my dir/recorder.cjs\" --no-warnings",
        ),
        ("NODE_V8_COVERAGE", "/mine/cov-1/children"),
        ("PYTHONPATH", "/mine"),
        ("PYTHONPYCACHEPREFIX", "/cache"),
        ("VITEST", "true"),
    ];
    let same: Vec<_> = user.iter().map(|(k, v)| format!("{k}={v}")).collect();
    assert_eq!(left(&user), same);
    let mixed = format!("{GRAPH} --max-old-space-size=99 {OBSERVE} --import \"/my dir/x.mjs\"");
    let own = "NODE_OPTIONS=--max-old-space-size=99 --import \"/my dir/x.mjs\"";
    assert_eq!(left(&[("NODE_OPTIONS", &mixed)]), [own]);
}

#[test]
fn the_plugin_of_a_pytest_run_leaves_the_users_path() {
    let temp = tempfile::tempdir().unwrap();
    let runtime = temp.path().join("runtime");
    std::fs::create_dir(&runtime).unwrap();
    std::fs::write(runtime.join("squeal_pytest.py"), "").unwrap();
    let runtime = runtime.to_str().unwrap();
    let run = |path: &str| {
        left(&[
            ("PYTHONPATH", path),
            ("PYTHONPYCACHEPREFIX", "/run/bytecode"),
            ("SQUEAL_PYTEST_ROOT", "/repo"),
        ])
    };
    assert_eq!(run(&format!("/a:/b:{runtime}")), ["PYTHONPATH=/a:/b"]);
    assert!(run(runtime).is_empty());
}
