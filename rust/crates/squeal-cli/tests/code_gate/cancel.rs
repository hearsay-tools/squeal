//! 032-1171: exercise the shipping signal path. Neither pipe closure nor a
//! wait on inherited descriptors should give a writer time to exit by itself.
use super::Repo;
use rustix::process::{Pid, Signal, kill_process};
use std::{
    fs,
    os::unix::process::ExitStatusExt,
    thread,
    time::{Duration, Instant},
};

#[test]
fn computed_require_warns_on_stderr_without_a_selected_test() {
    let r = Repo::new();
    r.put("x.cjs", "module.exports=()=>1");
    r.put(
        "a.test.cjs",
        "const n='./x.cjs';require('node:test')('one',()=>require(n)())",
    );
    r.commit();
    r.put("x.cjs", "module.exports=()=>2");
    let out = r
        .command(env!("CARGO_BIN_EXE_squeal"))
        .args(["code", "--base", "HEAD"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stdout)
            .contains("incomplete: no test Squeal runs loads its file")
    );
    assert_eq!(
        String::from_utf8(out.stderr).unwrap(),
        concat!(
            "squeal code: node:test: no test file to run\n",
            "squeal code: no test Squeal runs loads x.cjs: no Vitest or node:test project lists it, and no listed test file imports it. Its 1 changed function will read incomplete (no-loader). To measure it, give it to a runner (a nodeTest entry, with prepare when it needs a build); to skip its coverage, name it in coverage.exclude at the base.\n",
            "squeal code: node-test project \"node\": 0 of 1 test file with an incomplete static closure are in this check. The gate selects test files by their static imports, so the other one does not run for a changed path it loads only through a computed import() or require(). The --json report lists it in incompleteClosures.\n"
        )
    );
}

fn ending(signal: Option<Signal>, json: bool, stage: &str) {
    let r = Repo::new();
    let path = |name: &str| r.root().parent().unwrap().join("home").join(name);
    let beat = |name: &str| fs::metadata(path(name)).map_or(0, |f| f.len());
    let beats = || [beat("leader"), beat("child")];
    r.put(
        "writer.cjs",
        r#"
const file = process.argv[2] === 'child' ? 'child' : 'leader';
process.on('SIGTERM', () => require('fs').appendFileSync(process.env.HOME+'/term', 'x'));
if (file === 'leader') require('child_process').spawn(process.execPath,['writer.cjs','child']);
setInterval(() => require('fs').appendFileSync(process.env.HOME+'/'+file, 'x'), 15);
setTimeout(() => process.exit(1), 7000);
"#,
    );
    let test = stage.starts_with("test");
    if !test {
        let seconds = if signal.is_some() || stage == "budget" {
            30
        } else {
            2
        };
        r.put("squeal.config.json", &format!(r#"{{"nodeTest":[{{"name":"node","include":["*.test.cjs"],"prepare":{{"command":["node","writer.cjs"],"timeoutSeconds":{seconds}}}}}]}}"#));
    }
    r.put("a.test.cjs", "require('node:test')('a',()=>1)");
    r.commit();
    r.put(
        "a.test.cjs",
        if test {
            "require('./writer.cjs');require('node:test')('a',()=>2)"
        } else {
            "require('node:test')('a',()=>2)"
        },
    );
    let mut cmd = r.command(env!("CARGO_BIN_EXE_squeal"));
    if stage == "proof" {
        r.commit();
        cmd.args(["proof", "a.test.cjs", "--base", "HEAD^", "--case", "source"]);
    } else {
        cmd.args(["code", "--base", "HEAD"]);
    }
    if stage == "budget" || test && signal.is_none() {
        cmd.args(["--timeout", "4"]);
    }
    if json {
        cmd.arg("--json");
    }
    let mut cli = cmd
        .stdout(fs::File::create(path("out")).unwrap())
        .stderr(fs::File::create(path("err")).unwrap())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while beats().contains(&0)
        && start.elapsed() < Duration::from_secs(30)
        && cli.try_wait().unwrap().is_none()
    {
        thread::sleep(Duration::from_millis(10));
    }
    let before = beats();
    let mut sent = Instant::now();
    if let Some(sig) = signal
        && cli.try_wait().unwrap().is_none()
    {
        kill_process(Pid::from_child(&cli), sig).unwrap();
        if stage == "test-twice" {
            thread::sleep(Duration::from_millis(2));
            if cli.try_wait().unwrap().is_none() {
                sent = Instant::now();
                kill_process(Pid::from_child(&cli), sig).unwrap();
            }
        }
        if stage == "twice" {
            while beat("term") == 0 && sent.elapsed() < Duration::from_secs(1) {
                thread::sleep(Duration::from_millis(1));
            }
            assert!(cli.try_wait().unwrap().is_none());
            sent = Instant::now();
            kill_process(Pid::from_child(&cli), sig).unwrap();
        }
    }
    let status = cli.wait().unwrap();
    let elapsed = sent.elapsed();
    let at_exit = beats();
    thread::sleep(Duration::from_millis(150));
    let err = fs::read_to_string(path("err")).unwrap();
    let out = fs::read_to_string(path("out")).unwrap();
    assert!(!before.contains(&0), "not running: {before:?}: {err} {out}");
    assert_eq!(at_exit, beats(), "writing after exit: {status:?} {err}");
    if stage == "prepare" {
        assert!(
            err.starts_with(concat!(
                "squeal code: node:test: 1 test file to run (tests 1)\n",
                "squeal code: node:test: 1 test file to run here, up to 4 at once; no stored duration, so the time is unknown\n",
                "squeal code: node:test entry \"node\": prepare: node writer.cjs\n",
            )),
            "{err}"
        );
    }
    if let Some(sig) = signal {
        assert!(elapsed < Duration::from_secs(5), "{err}");
        if stage.ends_with("twice") {
            eprintln!("{stage}: second INT to exit: {elapsed:?}");
            assert!(elapsed < Duration::from_millis(500));
        }
        assert!(out.is_empty(), "{out}");
        if json {
            assert_eq!(status.code(), Some(3));
            assert!(err.ends_with("squeal code: the gate's process ended on SIGTERM without a whole report, so stdout stays empty\n"), "{err}");
        } else {
            assert_eq!(status.signal(), Some(sig.as_raw()));
        }
    } else {
        assert_eq!(status.code(), Some(3));
        if test {
            assert_eq!(
                squeal_json::parse(&out).unwrap()["budget"]["timedOut"].as_bool(),
                Some(true),
                "{out}"
            );
            return;
        }
        assert_eq!(
            squeal_json::parse(&out).unwrap()["runs"][0]["prepare"][0]["outcome"],
            "timed-out"
        );
        let budget = stage == "budget";
        assert_eq!(
            squeal_json::parse(&out).unwrap()["budget"]["timedOut"].as_bool(),
            Some(budget)
        );
        if budget {
            assert!(
                err.contains("prepare did not finish within the budget"),
                "{err}"
            );
        } else {
            assert!(err.contains("prepare did not finish within its timeoutSeconds, 2: its 1 selected test file does not run"), "{err}");
        }
    }
}

#[test]
fn signal_during_prepare() {
    for signal in [Signal::INT, Signal::TERM, Signal::HUP] {
        ending(Some(signal), signal == Signal::TERM, "prepare");
    }
}

#[test]
fn prepare_deadline() {
    ending(None, true, "prepare");
    ending(None, true, "budget");
}

#[test]
fn signal_twice() {
    ending(Some(Signal::INT), false, "twice");
    ending(Some(Signal::INT), false, "test-twice");
}

#[test]
fn signal_during_proof_prepare() {
    ending(Some(Signal::TERM), false, "proof");
}

#[test]
fn test_deadline() {
    ending(None, true, "test");
}

#[test]
fn signal_during_test() {
    ending(Some(Signal::INT), false, "test");
}
