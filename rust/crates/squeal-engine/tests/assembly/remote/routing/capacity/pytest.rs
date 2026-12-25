//! 032-730: pytest that has to run here, on the native host, at the width that
//! its permit gave it. The daemon always gives one. `pytest_native_fallback` has
//! none, so its options are the engine's own.
use super::*;

/// The fake machine has the install of this worktree, or it is not asked to run.
fn same_install(t: &Scratch) {
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.enable_kit();
    e.hold_until(Some(u64::MAX));
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        e.control().ready
    });
    let r = &e.kit().runners["py"];
    let env = object! {"runnerName"=>&r.runner_name,"runnerVersion"=>&r.runner_version,"adapterVersion"=>&r.adapter_version,"resolvedConfig"=>&r.resolved_config,"files"=>&r.files};
    e.shutdown().unwrap();
    fs::write(t.0.join("py-env"), to_string(&env)).unwrap();
}
fn on_demand(lanes: Value) -> Value {
    let Value::Object(mut entry) = lane("box", "local") else {
        unreachable!()
    };
    entry.insert("start", "on-demand");
    entry.insert("lanes", lanes);
    entry.into()
}
/// Here the test fails, on the fake machine each test passes.
fn engine(t: &Scratch, o: &Owner, lanes: Value) -> WorktreeEngine {
    // An install outside the worktree, which the machine then need not get.
    let python = crate::cancel::fixture(
        t,
        r#"import {syncFixture} from './test/helpers/pytest-env.ts';
const result = syncFixture('test/keys/validity/python', '3.13');
if (!result.ok) throw new Error(result.reason);
console.log(result.env.python);"#,
    );
    let project = object! {"name"=>"py","python"=>python,"include"=>array!["test_sample.py"]};
    let config = object! {"pytest"=>array![project],"baseline"=>object! {"onStart"=>"lookup-then-run-missing"}};
    t.write("squeal.config.json", &to_string(&config));
    t.write(".gitignore", "__pycache__/\n.pytest_cache/\n");
    t.write("test_sample.py", "def test_sample(): assert False\n");
    same_install(t);
    let peer = object! {"files"=>array!["test_sample.py"]};
    let e = with_capacity(t, on_demand(lanes), peer, Some(&o.seat));
    let peer = include_str!("../../peer.cjs");
    let files = "files: config.configFiles ?? [],";
    assert!(peer.contains(files));
    let env = r#"...JSON.parse(fs.readFileSync("py-env")),"#;
    let peer = peer.replace(files, &format!("{files} {env}"));
    fs::write(t.0.join("peer.cjs"), peer).unwrap();
    e.wake_remote(true).unwrap();
    e
}
fn edit(t: &Scratch, e: &mut WorktreeEngine) {
    t.write("test_sample.py", "def test_sample(): assert 0\n");
    e.reconcile();
}
fn ran_there(b: &ResultBatch) {
    assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
    assert_eq!(b.files[0].states[0].outcome, Outcome::Pass, "{b:?}");
}
fn ran_locally(b: &ResultBatch) {
    assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
    assert_eq!(b.files[0].remote, None, "{b:?}");
    assert_eq!(b.files[0].states[0].outcome, Outcome::Fail, "{b:?}");
}

/// The machine goes while it runs the file.
fn lost(name: &str, edited: bool) {
    let t = Scratch::new(name);
    let mut o = Owner::new(2);
    let gate = t.0.join("hold-run-test_sample.py");
    if !edited {
        fs::write(&gate, "").unwrap();
    }
    let mut e = engine(&t, &o, "all".into());
    if edited {
        ran_there(&o.result(&mut e));
        fs::write(&gate, "").unwrap();
        edit(&t, &mut e);
    }
    let open = |t: &Scratch| {
        let calls = calls(t);
        let line = calls.lines().find_map(|l| l.split_once(" open "));
        line.map(|(pid, _)| pid.to_owned())
    };
    until(|| {
        assert!(o.step(&mut e).is_none());
        open(&t).is_some()
    });
    fs::write(t.0.join("fail-pass"), "").unwrap();
    let mut kill = Command::new("/bin/kill");
    let pid = open(&t).unwrap();
    assert!(kill.args(["-9", &pid]).status().unwrap().success());
    if !edited {
        // It gives its place back and is queued again.
        let b = o.result(&mut e);
        assert_eq!(b.files[0].decision, Decision::Cancelled, "{b:?}");
    }
    ran_locally(&o.result(&mut e));
    assert_eq!(o.usage(), usage(0, 0));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_pytest_edit_whose_machine_is_lost_runs_here() {
    lost("pyedit", true);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_background_pytest_run_whose_machine_is_lost_runs_here() {
    lost("pybackground", false);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_pytest_edit_that_the_lane_keeps_runs_here_beside_its_machine() {
    let t = Scratch::new("pykept");
    let mut o = Owner::new(2);
    let mut e = engine(&t, &o, array!["background"]);
    ran_there(&o.result(&mut e));
    edit(&t, &mut e);
    ran_locally(&o.result(&mut e));
    assert_eq!(o.usage(), usage(0, 0));
    e.shutdown().unwrap();
}
