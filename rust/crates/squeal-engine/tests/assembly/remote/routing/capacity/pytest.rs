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
    // A source of the import paths is of the local selection, not of the key.
    let venv = std::path::Path::new(&python).ancestors().nth(2).unwrap();
    let site = venv.join("lib/python3.13/site-packages");
    fs::write(site.join("extra.pth"), "import finder\n").unwrap();
    fs::write(site.join("finder.py"), "# initial\n").unwrap();
    fs::write(t.0.join("site"), site.to_str().unwrap()).unwrap();
    let project = object! {"name"=>"py","python"=>python,"include"=>array!["test_sample.py"]};
    let config = object! {"pytest"=>array![project],"baseline"=>object! {"onStart"=>"lookup-then-run-missing"}};
    t.write("squeal.config.json", &to_string(&config));
    t.write(".gitignore", "__pycache__/\n.pytest_cache/\n");
    if !t.0.join("repo/test_sample.py").exists() {
        t.write("test_sample.py", "def test_sample(): assert False\n");
    }
    same_install(t);
    let mut e = with_capacity(t, on_demand(lanes), machine(), Some(&o.seat));
    wake(t, &mut e);
    e
}
fn machine() -> Value {
    object! {"files"=>array!["test_sample.py"]}
}
fn wake(t: &Scratch, e: &mut WorktreeEngine) {
    let peer = include_str!("../../peer.cjs");
    let files = "files: config.configFiles ?? [],";
    assert!(peer.contains(files));
    let env = r#"...JSON.parse(fs.readFileSync("py-env")),"#;
    let peer = peer.replace(files, &format!("{files} {env}"));
    fs::write(t.0.join("peer.cjs"), peer).unwrap();
    e.wake_remote(true).unwrap();
}
/// Another selection of the Python here, at the same key.
fn another_python(t: &Scratch) {
    let finder = fs::read_to_string(t.0.join("site")).unwrap() + "/finder.py";
    fs::write(finder, "# another\n").unwrap();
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

/// Whether the file is current when nothing more is due. No run comes until then.
fn at_rest(o: &mut Owner, e: &mut WorktreeEngine) -> bool {
    let mut since = Instant::now();
    until(|| {
        if let Some(b) = o.step(e) {
            panic!("a second run: {b:?}");
        }
        if !e.control().ready || e.status().running {
            since = Instant::now();
        }
        since.elapsed() > Duration::from_millis(1500)
    });
    let status = e.status();
    let file = &status.files[0];
    assert_eq!(file.known.as_ref().unwrap().key.as_ref(), Some(&file.key));
    file.current
}

/// The machine that runs the file goes.
fn cut_off(t: &Scratch, o: &mut Owner, e: &mut WorktreeEngine) {
    let open = |t: &Scratch| {
        let calls = calls(t);
        let line = calls.lines().find_map(|l| l.split_once(" open "));
        line.map(|(pid, _)| pid.to_owned())
    };
    until(|| {
        assert!(o.step(e).is_none());
        open(t).is_some()
    });
    fs::write(t.0.join("fail-pass"), "").unwrap();
    let mut kill = Command::new("/bin/kill");
    let pid = open(t).unwrap();
    assert!(kill.args(["-9", &pid]).status().unwrap().success());
}
/// The result that came back is current, but not for another Python.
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
    cut_off(&t, &mut o, &mut e);
    if !edited {
        // It gives its place back and is queued again.
        let b = o.result(&mut e);
        assert_eq!(b.files[0].decision, Decision::Cancelled, "{b:?}");
    }
    ran_locally(&o.result(&mut e));
    assert_eq!(o.usage(), usage(0, 0));
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());

    let key = e.status().files[0].key.clone();
    another_python(&t);
    e.reconcile();
    until(|| {
        assert!(o.step(&mut e).is_none());
        e.control().ready
    });
    let file = &e.status().files[0];
    assert!(!file.current && file.key == key, "{file:?}");
    ran_locally(&o.result(&mut e));
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());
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
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());
    edit(&t, &mut e);
    ran_locally(&o.result(&mut e));
    assert_eq!(o.usage(), usage(0, 0));
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());
    e.shutdown().unwrap();
}

/// It fails when `go` is there, and tells by `here` that it runs.
fn waiting(t: &Scratch) {
    let [here, go] = ["here", "go"].map(|n| t.0.join(n));
    let test = format!(
        "import os, time
def test_sample():
    open({here:?}, 'w').close()
    while not os.path.exists({go:?}): time.sleep(0.01)
    assert 0
"
    );
    t.write("test_sample.py", &test);
}
/// The machine is away when the run starts here and is back before it ends.
/// What the file is current by is then no longer the Python here (032-694).
fn back_meanwhile(name: &str, edited: bool) {
    let t = Scratch::new(name);
    let away = t.0.join("fail-pass");
    fs::write(&away, "").unwrap();
    let mut o = Owner::new(2);
    if !edited {
        waiting(&t);
    }
    let mut e = engine(&t, &o, "all".into());
    if edited {
        ran_locally(&o.result(&mut e));
        waiting(&t);
        e.reconcile();
    }
    until(|| {
        assert!(o.step(&mut e).is_none());
        t.0.join("here").exists()
    });
    let before = calls(&t).len();
    fs::remove_file(away).unwrap();
    e.wake_remote(true).unwrap();
    e.remote().unwrap().reach_now();
    e.reconcile();
    let mut since = Instant::now();
    until(|| {
        assert!(o.step(&mut e).is_none());
        if !e.control().ready || calls(&t).len() == before {
            since = Instant::now();
        }
        since.elapsed() > Duration::from_millis(500)
    });
    let key = e.status().files[0].key.clone();
    fs::write(t.0.join("go"), "").unwrap();
    ran_locally(&o.result(&mut e));
    assert_eq!(e.status().files[0].key, key);
    ran_there(&o.result(&mut e));
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_pytest_edit_whose_machine_is_back_before_it_ends_runs_there() {
    back_meanwhile("pyeditback", true);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_background_pytest_run_whose_machine_is_back_before_it_ends_runs_there() {
    back_meanwhile("pybackgroundback", false);
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_result_that_came_back_does_not_count_when_python_changed_meanwhile() {
    let t = Scratch::new("pychanged");
    let mut o = Owner::new(2);
    let mut e = engine(&t, &o, "all".into());
    ran_there(&o.result(&mut e));
    fs::write(t.0.join("hold-run-test_sample.py"), "").unwrap();
    waiting(&t);
    e.reconcile();
    cut_off(&t, &mut o, &mut e);
    until(|| {
        assert!(o.step(&mut e).is_none());
        t.0.join("here").exists()
    });
    another_python(&t);
    fs::write(t.0.join("go"), "").unwrap();
    let b = o.result(&mut e);
    assert_eq!(b.files[0].decision, Decision::Unstable, "{b:?}");
    assert!(!e.status().files[0].current);
    ran_locally(&o.result(&mut e));
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn a_pytest_run_that_its_machine_keeps_is_current() {
    let t = Scratch::new("pythere");
    let mut o = Owner::new(2);
    let mut e = engine(&t, &o, "all".into());
    ran_there(&o.result(&mut e));
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());
    edit(&t, &mut e);
    ran_there(&o.result(&mut e));
    assert!(at_rest(&mut o, &mut e), "{:?}", e.status());
    e.shutdown().unwrap();
}

/// 032-736: the key holds the install here, not that of the other machine, so
/// the store is not asked for a result at it.
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_on_another_machine_takes_no_stored_result() {
    let t = Scratch::new("py-stored");
    let mut o = Owner::new(2);
    let mut e = engine(&t, &o, "all".into());
    let asked = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let seen = asked.clone();
    e.dormant_results(move |_| {
        seen.store(true, std::sync::atomic::Ordering::SeqCst);
        Ok(Default::default())
    });
    ran_there(&o.result(&mut e));
    edit(&t, &mut e);
    ran_there(&o.result(&mut e));
    assert!(!asked.load(std::sync::atomic::Ordering::SeqCst));
    e.shutdown().unwrap();
}

/// 032-741: the machine is gone at the restart, so the Python here is listed.
/// The key is the same, but a pass from there does not stand for it.
#[test]
#[ignore = "requires SQUEAL_NODE, pnpm install and uv Python 3.13"]
fn pytest_that_ran_on_another_machine_is_not_current_after_a_restart_without_it() {
    let t = Scratch::new("py-restart");
    let mut o = Owner::new(2);
    let mut e = engine(&t, &o, "all".into());
    ran_there(&o.result(&mut e));
    assert!(at_rest(&mut o, &mut e));
    let seed = crate::start_cut::stored(e);
    let known = seed.known[0].1.clone();
    fs::write(t.0.join("fail-pass"), "").unwrap();
    let mut e = seeded_peer(&t, machine(), Some(&o.seat), t.reg(), seed, |_| {});
    wake(&t, &mut e);
    until(|| {
        assert!(o.step(&mut e).is_none());
        e.status().files.first().is_some_and(|f| !f.key.is_empty())
    });
    let file = e.status().files.remove(0);
    assert_eq!(file.known.as_ref(), Some(&known));
    assert_eq!(known.key, Some(file.key));
    assert!(!file.current);
    ran_locally(&o.result(&mut e));
    assert!(at_rest(&mut o, &mut e));
    e.shutdown().unwrap();
}
