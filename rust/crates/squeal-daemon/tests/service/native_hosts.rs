//! Real daemon, clone socket, native engine and private scratch store.
use super::*;
use std::{path::PathBuf, process::Command};

// Share 032-279's offline setup, including its embedded-reporter fallback
// on bare Python builders. Only fixture setup inherits the test runner PATH.
#[path = "../../../squeal-engine/tests/assembly/python.rs"]
mod python;
struct Scratch(PathBuf);
impl Scratch {
    fn write(&self, file: &str, body: &str) {
        fs::write(self.0.join("repo").join(file), body).unwrap();
    }
}

fn native_settings() -> (tempfile::TempDir, Settings) {
    let tmp = repo();
    let home = tmp.path().canonicalize().unwrap();
    let root = home.join("repo");
    let bin = home.join("bin");
    fs::create_dir(&bin).unwrap();
    assert!(
        !Command::new("/bin/sh")
            .env_clear()
            .env("PATH", &bin)
            .args(["-c", "command -v node"])
            .status()
            .unwrap()
            .success()
    );
    let settings = Settings {
        root,
        git: "/usr/bin/git".into(),
        home: home.clone(),
        node: PathBuf::new(),
        bundle: home.join("no-js-bundle"),
        env: [
            ("PATH".into(), bin.into()),
            ("GIT_CONFIG_NOSYSTEM".into(), "1".into()),
        ]
        .into(),
    };
    (tmp, settings)
}

fn fixture() -> (tempfile::TempDir, Settings) {
    let (tmp, s) = native_settings();
    python::python(&Scratch(s.home.clone()));
    (tmp, s)
}

fn register_native(settings: Settings) -> (Daemon, String) {
    let path = &settings.env[std::ffi::OsStr::new("PATH")];
    let d = Daemon::init_with_path(&settings.root, Path::new(path));
    squeal_daemon::hook_registration::before_engine(&d.scratch, &settings, |env| {
        assert!(env.session_node().is_none());
        Ok(())
    })
    .unwrap();
    let v = call(
        &d,
        Request::Register {
            settings,
            replace: None,
        },
    )
    .unwrap();
    (d, v["registration"].as_str().unwrap().into())
}

fn settled(d: &Daemon, id: &str, failures: i64) -> String {
    let pid = call(d, Request::Stats).unwrap()["pid"].clone();
    let mut key = None;
    wait(|| {
        let v = call(
            d,
            Request::Status {
                root: d.root.clone(),
                registration: id.into(),
                files: true,
            },
        )
        .unwrap();
        let o = &v["observation"];
        assert_eq!(o["problem"].as_bool(), Some(false), "{v:?}");
        assert_eq!(o["lastLoss"].as_bool(), Some(false), "{v:?}");
        let f = &v["files"][0];
        let again = f["looksAgain"].as_bool() == Some(true);
        if again || f["current"].as_bool() != Some(true) || f["known"]["fail"] != failures {
            return false;
        }
        assert_eq!(o["fileCount"], 1);
        assert_eq!(v["hostPids"], squeal_json::array![pid.clone()]);
        assert_eq!(f["project"], "py");
        assert_eq!(f["path"], "test_sample.py");
        assert_eq!(f["phase"], "settled");
        assert_eq!(f["known"]["unknown"], 0);
        if failures == 0 {
            assert!(f["known"]["pass"].as_i64().unwrap() > 0);
        }
        key = Some(f["key"].as_str().unwrap().to_owned());
        true
    });
    assert_native(&d.scratch);
    key.unwrap()
}

fn assert_native(scratch: &squeal_daemon::scratch::Scratch) {
    let (producer, runner, version): (String, String, String) = writer::snapshot(scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT json_extract(descriptor,'$.nodeVersion'),
                    json_extract(descriptor,'$.runnerName'), json_extract(descriptor,'$.runnerVersion')
             FROM environments JOIN worktree_environment_hashes USING(hash)",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
        )
    })
    .unwrap();
    eprintln!("scratch producer: {runner} {version} ({producer})");
    assert_eq!(producer, "native");
}

fn consumer(d: &Daemon, agent: &str) -> Generation {
    let opened = call(
        d,
        Request::HookLifecycle {
            root: d.root.clone(),
            hook: start(agent, "new"),
        },
    )
    .unwrap();
    let LifecycleReply::Opened(g) = LifecycleReply::decode(&opened).unwrap() else {
        panic!("expected a consumer")
    };
    g
}

fn before(d: &Daemon, id: &str, agent: &str, g: &Generation) -> Answer {
    let hook = event(
        agent,
        Some(g.clone()),
        Event::Before {
            tool: "Bash".into(),
            command: Some("pytest test_sample.py".into()),
            cwd: d.root.to_str().unwrap().into(),
            stays: false,
        },
    );
    let v = call(
        d,
        Request::Hook {
            root: d.root.clone(),
            registration: id.into(),
            hook,
        },
    )
    .unwrap();
    let HookReply::Answer {
        generation: Some(actual),
        report: None,
        answer,
    } = HookReply::decode(&v).unwrap()
    else {
        panic!("expected immediate answer")
    };
    assert!(g == &actual);
    answer
}

#[test]
fn pytest_without_node_denies_current_but_not_an_edited_file() {
    let (_tmp, s) = fixture();
    let home = s.home.clone();
    fs::write(
        s.root.join("squeal.config.json"),
        r#"{
        "pytest":[{"name":"py","include":["test_sample.py"]}],
        "baseline":{"onStart":"lookup-then-run-missing"},"testCommand":{"denyWhenCurrent":true}
    }"#,
    )
    .unwrap();
    let (d, id) = register_native(s);
    let pass = settled(&d, &id, 0);
    let g = consumer(&d, "main");
    let Answer::Deny(text) = before(&d, &id, "main", &g) else {
        panic!("expected a current pytest denial");
    };
    assert!(text.as_str().unwrap().contains("test_sample.py"));
    assert!(matches!(before(&d, &id, "main", &g), Answer::Silent));

    // A different consumer has not spent its denial. Keep execution open
    // until Before observes the pending selection, not the previous pass.
    let g = consumer(&d, "other");
    fs::write(
        d.root.join("test_sample.py"),
        r#"import os, shutil, time
from pathlib import Path
def test_sample():
    assert shutil.which('node') is None
    home = Path(os.environ['HOME'])
    (home / 'started').touch()
    for _ in range(3000):
        if (home / 'release').exists(): break
        time.sleep(.01)
    assert False, 'broken'
"#,
    )
    .unwrap();
    wait(|| home.join("started").exists());
    assert!(matches!(before(&d, &id, "other", &g), Answer::Silent));
    fs::write(home.join("release"), "").unwrap();
    assert_ne!(pass, settled(&d, &id, 1));
    assert!(matches!(before(&d, &id, "other", &g), Answer::Deny(_)));
    d.shutdown();
}

#[test]
fn unregister_reaps_the_in_flight_python_process() {
    use rustix::process::{Pid, test_kill_process};
    let (_tmp, s) = fixture();
    let started = s.home.join("pid");
    fs::write(
        s.root.join("test_sample.py"),
        r#"import os, time
from pathlib import Path
def test_sample():
    (Path(os.environ['HOME']) / 'pid').write_text(str(os.getpid()))
    time.sleep(60)
"#,
    )
    .unwrap();
    let (d, id) = register_native(s);
    let pid = || {
        fs::read_to_string(&started)
            .ok()?
            .parse()
            .ok()
            .and_then(Pid::from_raw)
    };
    wait(|| pid().is_some());
    let pid = pid().unwrap();
    test_kill_process(pid).unwrap();
    let exit = call(
        &d,
        Request::Unregister {
            root: d.root.clone(),
            registration: id,
        },
    )
    .unwrap();
    assert_eq!(exit["failed"].as_bool(), Some(false));
    assert_eq!(exit["cleanupFailed"].as_bool(), Some(false));
    assert_eq!(test_kill_process(pid), Err(rustix::io::Errno::SRCH));
    d.shutdown();
}

#[path = "native_container.rs"]
mod container;

#[path = "native_process.rs"]
mod process;

#[test]
fn absent_node_is_not_a_fallback_for_bad_session_tools() {
    let (_tmp, s) = native_settings();
    let d = Daemon::init_with_path(&s.root, &s.home.join("bin"));
    let refused = |settings| {
        let result = call(
            &d,
            Request::Register {
                settings,
                replace: None,
            },
        );
        assert_eq!(result, Err(Refusal::Invalid));
    };
    let mut bad = s.clone();
    bad.git = s.home.join("missing-git");
    refused(bad);
    let mut bad = s.clone();
    bad.node = s.home.join("missing-node");
    bad.bundle = s.git.clone();
    refused(bad);
    let mut bad = s;
    bad.node = bad.git.clone();
    refused(bad); // Supplied executable still requires a readable JS bundle.
    d.shutdown();
}

#[path = "native_proof.rs"]
mod proof;
