use super::*;
use squeal_engine::{assembly::ProcessProject, outcomes::Kind};
use squeal_keys::digest::sha256_text;
use std::ffi::OsStr;

pub(super) fn registration(t: &Scratch) -> Registration {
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

pub(super) fn inventory(e: &mut WorktreeEngine, check: impl FnOnce(&squeal_engine::keying::Index)) {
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

pub(super) fn cancel(t: &Scratch, e: &mut WorktreeEngine, now: u64) {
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
        let d = &index.projects["py"].environment.descriptor;
        assert_eq!(d.node_version, "native");
        assert_eq!(d.installed_dependencies.len(), 64);
        assert_eq!(d.installed_dependencies, index.projects["py"].installed);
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
    assert_eq!(
        fail.files[0].states[0].fingerprint.as_ref().unwrap(),
        "ProcessError: broken @ ?"
    );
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

#[test]
fn imported_python_file_is_learned_before_any_pass() {
    let t = Scratch::new("learn");
    python(&t);
    t.write(
        "test_sample.py",
        "from importlib import import_module as load\ndef test_sample(): assert load('helper').ok\n",
    );
    t.write("helper.py", "ok=True\n");
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let mut sent = None;
    until(|| {
        assert!(pump(&mut e, 0).is_none());
        sent = e.status().files.first().map(|f| f.key.clone());
        e.status().executing
    });
    let pass = result(&mut e, 0);
    assert_eq!(pass.files[0].decision, Decision::Accepted, "{pass:?}");
    // Under the key that names the import, which had not moved (032-671).
    assert_ne!(sent.as_ref(), Some(&pass.files[0].key));
    t.write("helper.py", "ok=False\n");
    e.reconcile();
    let fail = result(&mut e, 1);
    assert_eq!(fail.files[0].transitions[0].kind, Kind::PassToFail);
    e.shutdown().unwrap();
}

#[test]
fn changed_ignored_install_withholds_and_rekeys_before_launch() {
    let t = Scratch::new("venv");
    python(&t);
    let mut reg = registration(&t);
    reg.cli = t.0.join("no-js-bundle");
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    inventory(&mut e, |_| {});
    let site = Command::new(t.0.join("repo/.venv/bin/python"))
        .args([
            "-c",
            "import sysconfig;print(sysconfig.get_path('purelib'))",
        ])
        .output()
        .unwrap();
    let site = PathBuf::from(std::str::from_utf8(&site.stdout).unwrap().trim());
    fs::write(site.join("extra.pth"), "# install changed\n").unwrap();
    let moved = result(&mut e, 0);
    assert!(moved.files[0].states.is_empty(), "{moved:?}");
    assert!(
        moved
            .failure
            .as_ref()
            .unwrap()
            .to_string_lossy()
            .contains("environment changed")
    );
    let pass = result(&mut e, 0);
    assert_ne!(moved.files[0].key, pass.files[0].key);
    assert_eq!(pass.files[0].decision, Decision::Accepted, "{pass:?}");
    e.shutdown().unwrap();
}

#[path = "proof.rs"]
mod proof;

#[test]
fn result_ack_survives_removal_from_the_new_inventory() {
    let t = Scratch::new("disappeared");
    python(&t);
    t.write(
        "test_sample.py",
        "import os\ndef test_sample(): os.unlink(__file__)\n",
    );
    let mut e = WorktreeEngine::start(registration(&t), Seed::default(), 0).unwrap();
    let report = result(&mut e, 0);
    assert_ne!(report.files[0].decision, Decision::Accepted);
    assert!(e.status().files.is_empty());
    e.shutdown().unwrap();
}
