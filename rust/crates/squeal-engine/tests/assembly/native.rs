use super::*;
use squeal_engine::{assembly::ProcessProject, outcomes::Kind};
use squeal_keys::digest::sha256_text;
use std::ffi::OsStr;

fn registration(t: &Scratch) -> Registration {
    let mut reg = t.reg();
    let bin = t.0.join("bin");
    fs::create_dir_all(&bin).unwrap();
    assert!(
        !Command::new("/bin/sh")
            .env_clear()
            .env("PATH", &bin)
            .args(["-c", "command -v node"])
            .status()
            .unwrap()
            .success()
    );
    reg.env = WorktreeEnv::new(
        t.0.join("repo"),
        t.0.join("tmp"),
        t.0.clone(),
        "/usr/bin/git".into(),
        None,
        [("PATH".into(), bin.into())].into(),
    )
    .unwrap();
    reg
}

fn python(t: &Scratch) {
    t.write(".gitignore", ".venv/\n__pycache__/\n.pytest_cache/\n");
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"env":{"allowlist":["PATH"]},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    t.write(
        "test_sample.py",
        "import shutil\ndef test_sample():\n    assert shutil.which('node') is None\n",
    );
    let root = t.0.join("repo");
    assert!(
        Command::new("python3")
            .args(["-m", "venv", "--without-pip", ".venv"])
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    if Command::new("uv")
        .args([
            "pip",
            "install",
            "--offline",
            "--no-python-downloads",
            "--python",
            ".venv/bin/python",
            "pytest",
        ])
        .current_dir(&root)
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let install = Command::new("python3").current_dir(&root).args(["-c",r#"
import pathlib, subprocess, sys
site = pathlib.Path(subprocess.check_output(['.venv/bin/python','-c',"import sysconfig;print(sysconfig.get_path('purelib'))"], text=True).strip())
try:
    import pytest
except ImportError:
    (site / 'pytest').mkdir()
    (site / 'pytest/__init__.py').write_text('def hookimpl(**kw): return lambda f:f\n')
    sys.exit(42)
(site / 'pytest').symlink_to(pathlib.Path(pytest.__file__).parent)
(site / 'system.pth').write_text('\n'.join(p for p in sys.path if p))
"#]).status().unwrap();
    if install.code() == Some(42) {
        // Offline bare Python CI still exercises the actual embedded pytest hooks.
        t.write("pytest.py",r#"
__version__="fixture"
def hookimpl(**kw): return lambda f:f
if __name__ == '__main__':
    from types import SimpleNamespace as Record
    import runpy, sys, squeal_pytest as plugin
    path=sys.argv[-1]
    item=Record(nodeid=path+'::test_sample',name='test_sample',path=path)
    plugin.pytest_collection_finish(Record(items=[item]))
    protocol=plugin.pytest_runtest_protocol(item,None)
    next(protocol)
    try:
        runpy.run_path(path)['test_sample']()
        error=None
    except AssertionError as e:
        error='E   AssertionError: '+str(e)
    for phase in ['call','teardown']:
        bad=phase=='call' and error
        plugin.pytest_runtest_logreport(Record(nodeid=item.nodeid,when=phase,outcome='failed' if bad else 'passed',duration=.005,location=(path,0,''),longrepr=error if bad else None))
    next(protocol,None)
    plugin.pytest_sessionfinish(None,int(bool(error)))
    sys.exit(int(bool(error)))
"#);
    } else {
        assert!(install.success());
    }
}

fn inventory(e: &mut WorktreeEngine, check: impl FnOnce(&squeal_engine::keying::Index)) {
    until(|| {
        e.step(0, 1000).unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        if let Some((token, write)) = e.pending() {
            if matches!(write, Write::Inventory(_)) {
                return true;
            }
            e.ack(token).unwrap();
        }
        false
    });
    let (token, Write::Inventory(index)) = e.pending().unwrap() else {
        unreachable!()
    };
    check(index);
    e.ack(token).unwrap();
}

fn cancel(t: &Scratch, e: &mut WorktreeEngine, now: u64) {
    until(|| {
        assert!(pump(e, now).is_none());
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        t.0.join("tmp/started").exists()
    });
    assert!(e.control().executing);
    e.cancel().unwrap();
    let cancelled = result(e, now);
    assert_eq!(cancelled.end, End::Cancelled, "{cancelled:?}");
    assert_eq!(cancelled.files[0].decision, Decision::Cancelled);
    assert!(cancelled.files[0].states.is_empty());
}

#[test]
fn pytest_without_node() {
    let t = Scratch::new("pytest");
    python(&t);
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    inventory(&mut e, |index| {
        assert_eq!(
            index.projects["py"].environment.descriptor.node_version,
            "native"
        )
    });
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].decision, Decision::Accepted, "{pass:?}");
    assert_eq!(pass.files[0].states[0].outcome, Outcome::Pass);
    t.write(
        "test_sample.py",
        "def test_sample():\n    assert False, 'broken'\n",
    );
    e.reconcile();
    let fail = result(&mut e, 1);
    assert_ne!(pass.files[0].key, fail.files[0].key);
    assert_eq!(fail.files[0].transitions[0].kind, Kind::PassToFail);
    let state = &fail.files[0].states[0];
    assert!(state.duration_ms.is_some() && state.fingerprint.is_some());
    assert!(
        state
            .summary
            .as_ref()
            .unwrap()
            .to_string_lossy()
            .contains("broken")
    );
    t.write("test_sample.py", "def test_sample():\n    assert True\n");
    e.reconcile();
    let fixed = result(&mut e, 2);
    assert_eq!(fixed.files[0].transitions[0].kind, Kind::FailToPass);
    t.write("test_sample.py","import os,time\ndef test_sample():\n    open(os.environ['TMPDIR']+'/started','w').close()\n    time.sleep(60)\n");
    e.reconcile();
    cancel(&t, &mut e, 3);
    e.shutdown().unwrap();
}

#[test]
fn process_without_node() {
    let t = Scratch::new("process");
    t.write("squeal.config.json",r#"{"baseline":{"onStart":"lookup-then-run-missing"},"requires":{"commands":["never-run"]}}"#);
    t.write("check.sh", "! command -v node");
    let mut reg = registration(&t);
    reg.processes.push(ProcessProject {
        project: "shell".into(),
        file: "check.sh".into(),
        argv: vec!["/bin/sh".into(), "check.sh".into()],
    });
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    inventory(&mut e, |index| {
        assert_eq!(
            index.projects["shell"].environment.descriptor.node_version,
            "native"
        )
    });
    assert_eq!(result(&mut e, 0).files[0].states[0].outcome, Outcome::Pass);
    t.write("check.sh", "echo broken >&2; exit 42");
    e.reconcile();
    let fail = result(&mut e, 1);
    assert_eq!(fail.files[0].transitions[0].kind, Kind::PassToFail);
    assert!(fail.files[0].states[0].fingerprint.is_some());
    t.write("check.sh", "exit 0");
    e.reconcile();
    assert_eq!(
        result(&mut e, 2).files[0].transitions[0].kind,
        Kind::FailToPass
    );
    t.write("check.sh", r#": > "$TMPDIR/started"; exec /bin/sleep 60"#);
    e.reconcile();
    cancel(&t, &mut e, 3);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn mixed_producers() {
    let t = Scratch::new("mixed");
    python(&t);
    t.write("squeal.config.json",r#"{"pytest":[{"name":"py","include":["test_sample.py"]}],"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"env":{"allowlist":["PATH"]},"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#);
    let mut reg = registration(&t);
    let node = t.reg().env.session_node().unwrap().to_owned();
    let version = Command::new(&node).arg("--version").output().unwrap();
    t.write(
        ".node-version",
        std::str::from_utf8(&version.stdout).unwrap(),
    );
    let original = reg.env.vars()[OsStr::new("PATH")].clone();
    let js = squeal_worktree::path_first(&node, Some(&original)).unwrap();
    let py = std::env::join_paths([t.0.join("repo/.venv/bin"), original.into()]).unwrap();
    reg.env = WorktreeEnv::new(
        reg.env.root().into(),
        reg.env.temp().into(),
        t.0.clone(),
        reg.env.git().into(),
        Some(node),
        reg.env.vars().clone(),
    )
    .unwrap();
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    inventory(&mut e, |index| {
        for (project, path) in [("app", js), ("py", py)] {
            let d = &index.projects[project].environment.descriptor;
            assert_eq!(d.node_version == "native", project == "py");
            assert_eq!(
                d.env_hash,
                sha256_text(&squeal_json::to_string(&array![array![
                    "PATH",
                    path.to_str().unwrap()
                ]]))
            );
        }
    });
    for _ in 0..2 {
        let r = result(&mut e, 0);
        assert_eq!(r.files[0].decision, Decision::Accepted, "{r:?}");
        assert_eq!(r.files[0].states[0].outcome, Outcome::Pass);
    }
    assert!(e.status().files.iter().all(|f| f.current));
    e.shutdown().unwrap();
}
