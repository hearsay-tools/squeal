use super::*;

#[test]
fn wait_alone_never_creates_a_checkout() {
    let repo = Repo::pair(PASS, FAIL);
    let args = ["status", "--at", "HEAD~1", "--wait", "0", "a.test.mjs"];
    let rust = repo.json(false, &args, 3);
    assert!(!repo.0.path().join("repo/.git/squeal").exists());
    assert_eq!(normalized(&rust), normalized(&repo.json(true, &args, 3)));
}
struct Cleanup<'a>(&'a Repo, bool);
impl Drop for Cleanup<'_> {
    fn drop(&mut self) {
        if self.1 && std::thread::panicking() {
            self.0.diagnostics();
        }
        self.0.cli(self.1, &["stop", "--at", "HEAD~1"]);
        self.0.cli(self.1, &["stop"]);
    }
}
#[test]
fn queue_changed_then_fill_missing() {
    let r = shared_key_fixture();
    let _stop = Cleanup(&r, false);
    let first = r.json(
        false,
        &["status", "--at", "HEAD~1", "--run", "--wait=15000"],
        3,
    );
    assert_eq!(first["counts"]["pass -> fail"], 1, "{first:?}");
    assert_eq!(first["run"]["notSelected"], 1, "{first:?}");
    let second = r.json(
        false,
        &["status", "--at=HEAD~1", "--all-missing", "--run", "--wait"],
        0,
    );
    assert_eq!(second["run"]["now"]["files"], 1);
    assert_eq!(second["run"]["now"]["reached"].as_bool(), Some(true));
    assert_eq!(second["run"]["now"]["known"], 1);
    assert_eq!(second["counts"]["unchanged"], 1);
    assert_eq!(second["files"][0]["now"]["failed"][0], "broken");
}
fn active_json(v: &Value) -> String {
    let mut json = normalized(v);
    if let Some(tree) = v["run"]["commit"]["tree"].as_str() {
        json = json.replace(tree, "<tree>").replace(
            Path::new(tree).parent().unwrap().to_str().unwrap(),
            "<folder>",
        )
    }
    regex::Regex::new(r#""worktreeId": "[a-f0-9]+""#)
        .unwrap()
        .replace_all(&json, "\"worktreeId\": \"<id>\"")
        .into_owned()
}
// Both sides must observe the missing key at admission. A trivial b may
// finish on one daemon before the other even takes its first snapshot.
fn shared_key_fixture() -> Repo {
    Repo::fixture(
        PASS,
        FAIL,
        "import test from 'node:test';test('works',()=>new Promise(r=>setTimeout(r,1500)))",
        "{}",
    )
}
#[test]
fn live_parity_and_stop() {
    let run = |ts| {
        let r = shared_key_fixture();
        let initial = r.git(&["worktree", "list", "--porcelain"]);
        let _stop = Cleanup(&r, ts);
        r.start(ts);
        let first = r.json(
            ts,
            &["status", "--at", "HEAD~1", "--run", "--wait=15000"],
            3,
        );
        assert_eq!(first["now"]["kind"], "daemon", "{first:?}");
        let tree = Path::new(first["run"]["commit"]["tree"].as_str().unwrap());
        assert!(tree.is_dir());
        let second = r.json(
            ts,
            &["status", "--at=HEAD~1", "--all-missing", "--run", "--wait"],
            0,
        );
        assert_eq!(second["counts"]["pass -> fail"], 1, "{second:?}");
        assert_eq!(second["counts"]["unchanged"], 1, "{second:?}");
        let joined = r.json(ts, &["status", "--at=HEAD~1", "--wait"], 0);
        let text = r.output(ts, &["status", "--at=HEAD~1", "--wait", "--full"], 0);
        let stop = r.output(ts, &["stop", "--at", "HEAD~1"], 0);
        assert!(!tree.exists(), "{stop}");
        assert_eq!(initial, r.git(&["worktree", "list", "--porcelain"]));
        let text = regex::Regex::new(r"\d+\.\d s")
            .unwrap()
            .replace_all(&text.replace(tree.to_str().unwrap(), "<tree>"), "<elapsed>")
            .into_owned();
        [
            active_json(&first),
            active_json(&second),
            active_json(&joined),
            text,
        ]
    };
    compare_live(run);
}
#[test]
fn join_pending_does_not_repeat() {
    // These are two real daemons and two separate multi-second waits. Replay
    // the same OS inputs, not an estimate from the other implementation.
    let mut samples = std::collections::VecDeque::new();
    let run = |ts| {
        let slow = r#"import test from 'node:test';
            import {appendFileSync, existsSync} from 'node:fs';
            test('works', async () => {
                appendFileSync(process.env.HOME+'/executed', 'x');
                for (let i=0; i<400 && !existsSync(process.env.HOME+'/release'); i++)
                    await new Promise(r=>setTimeout(r,50));
                await new Promise(r=>setTimeout(r,900));
            })"#;
        // The changed test must run before the commit daemon finishes setup.
        // Otherwise setup can consume the whole wait before `now` is asked.
        let preinstall = r#"node -e "
            const fs = require('fs');
            setInterval(() => { if (fs.existsSync(process.env.HOME+'/now')) process.exit(0) }, 50);
            setTimeout(() => process.exit(1), 20000);
        ""#;
        let manifest =
            squeal_json::object! {"scripts"=>squeal_json::object! {"preinstall"=>preinstall}};
        let now = format!(
            "import {{appendFileSync}} from 'node:fs';appendFileSync(process.env.HOME+'/now','x');{FAIL}"
        );
        let r = Repo::fixture(slow, &now, PASS, &squeal_json::to_string(&manifest));
        let _stop = Cleanup(&r, ts);
        r.start(ts);
        let mut compare = |args: &[&str]| {
            let sample = r.0.path().join("sample.mjs");
            if ts {
                let (load, cpus) = samples.pop_front().unwrap();
                fs::write(&sample,format!("import os from 'node:os';import {{syncBuiltinESMExports}} from 'node:module';os.loadavg=()=>[{load},0,0];os.availableParallelism=()=>{cpus};syncBuiltinESMExports();")).unwrap();
                let result = r.output(ts, args, 3);
                fs::remove_file(sample).unwrap();
                return result;
            }
            // Sample through the wait. If the one-minute average ticks while
            // the command runs, either real sample is possible at report time.
            let mut observed = vec![];
            let result = std::thread::scope(|scope| {
                let cmd = scope.spawn(|| r.output(ts, args, 3));
                loop {
                    let host = squeal_presence::host::host_load();
                    observed.push((host.one_minute.unwrap(), host.cpus));
                    if cmd.is_finished() {
                        break;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                cmd.join().unwrap()
            });
            let printed = if args.contains(&"--json") {
                let v = squeal_json::parse(&result).unwrap();
                v["run"]["estimate"]["commit"]
                    .get("load")
                    .map(ToString::to_string)
            } else {
                result
                    .split_once(", times ")
                    .map(|(_, tail)| tail.split_whitespace().next().unwrap().to_string())
            };
            let matched = observed.iter().rev().find(|&&(load, cpus)| {
                let f = (load / cpus as f64 * 100.).round() / 100.;
                (f > 1.).then(|| f.to_string()) == printed
            });
            samples
                .push_back(*matched.expect("estimate must report an observed host load per CPU"));
            result
        };
        let first = squeal_json::parse(&compare(&[
            "status",
            "--at=HEAD~1",
            "--run",
            "--wait=8000",
            "--json",
        ]))
        .unwrap();
        assert_eq!(first["run"]["now"]["known"], 1, "{first:?}");
        assert_eq!(first["files"][0]["now"]["state"], "fail", "{first:?}");
        assert_eq!(first["run"]["commit"]["running"], 1, "{first:?}");
        assert_eq!(first["now"]["kind"], "daemon", "{first:?}");
        // The TS daemon automatically retries a new failure. Joining must
        // add no execution to the ones that produced the first answer.
        let executions = || fs::read_to_string(r.0.path().join("home/now")).unwrap();
        let initial = executions();
        let tree = Path::new(first["run"]["commit"]["tree"].as_str().unwrap());
        let pending =
            squeal_json::parse(&compare(&["status", "--at=HEAD~1", "--wait=0", "--json"])).unwrap();
        assert_eq!(
            pending["run"]["commit"]["tree"],
            first["run"]["commit"]["tree"]
        );
        assert_eq!(pending["run"]["commit"]["running"], 1, "{pending:?}");
        let text = compare(&["status", "--at=HEAD~1", "--wait=0"]);
        let estimate = text
            .lines()
            .find(|line| line.starts_with("Still to run,"))
            .expect(&text);
        fs::write(r.0.path().join("home/release"), "").unwrap();
        let join = r.json(ts, &["status", "--at=HEAD~1", "--wait", "a.test.mjs"], 0);
        assert_eq!(join["run"]["resolved"]["commit"][0], "a.test.mjs");
        assert_eq!(
            fs::read_to_string(r.0.path().join("home/executed")).unwrap(),
            "x"
        );
        assert_eq!(executions(), initial);
        r.output(ts, &["stop", "--at", "HEAD~1"], 0);
        assert!(!tree.exists());
        [
            active_json(&first),
            active_json(&pending),
            estimate.to_owned(),
            active_json(&join),
        ]
    };
    compare_live(run);
}
#[test]
fn run_keeps_an_explicit_stop() {
    let run = |ts| {
        let r = Repo::pair(PASS, FAIL);
        let _stop = Cleanup(&r, ts);
        r.output(ts, &["stop", "--until-start"], 0);
        let v = r.json(
            ts,
            &["status", "--at=HEAD~1", "--run", "--wait", "a.test.mjs"],
            3,
        );
        assert_eq!(v["now"]["kind"], "unserved");
        active_json(&v)
    };
    assert_eq!(run(true), run(false));
}
#[test]
fn zero_wait_continues_setup_and_stops_pending_run() {
    let r = Repo::pair(
        "import test from 'node:test';test('works',async()=>{await new Promise(r=>setTimeout(r,7000))})",
        FAIL,
    );
    let initial = r.git(&["worktree", "list", "--porcelain"]);
    let _stop = Cleanup(&r, false);
    let v = r.json(false, &["status", "--at=HEAD~1", "--run", "--wait=0"], 3);
    let tree = Path::new(v["run"]["commit"]["tree"].as_str().unwrap());
    assert!(tree.is_dir());
    let v = r.json(false, &["status", "--at=HEAD~1", "--wait=4000"], 3);
    assert_eq!(v["run"]["commit"]["running"], 1, "{v:?}");
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    assert!(!tree.exists());
    assert_eq!(initial, r.git(&["worktree", "list", "--porcelain"]));
}
#[test]
fn stop_during_install_never_registers_late() {
    let r = Repo::pair(PASS, FAIL);
    r.put(
        "package.json",
        r#"{"scripts":{"preinstall":"node -e \"setTimeout(()=>{},10000)\""}}"#,
    );
    r.git(&["commit", "-qam", "installer"]);
    r.put("a.test.mjs", PASS);
    r.git(&["commit", "-qam", "fix"]);
    let initial = r.git(&["worktree", "list", "--porcelain"]);
    let _stop = Cleanup(&r, false);
    let v = r.json(false, &["status", "--at=HEAD~1", "--run", "--wait=0"], 3);
    assert_eq!(v["run"]["commit"]["setup"], "install");
    let start = std::time::Instant::now();
    r.output(false, &["stop", "--at", "HEAD~1"], 0);
    assert!(start.elapsed() < std::time::Duration::from_secs(8));
    assert_eq!(initial, r.git(&["worktree", "list", "--porcelain"]));
}
#[test]
fn modified_checkout_is_not_a_commit_result_and_is_reaped() {
    let r = Repo::pair(PASS, FAIL);
    r.put(
        "package.json",
        r#"{"scripts":{"postinstall":"echo changed > a.test.mjs"}}"#,
    );
    r.git(&["commit", "-qam", "installer"]);
    r.put("a.test.mjs", PASS);
    r.git(&["commit", "-qam", "fix"]);
    let initial = r.git(&["worktree", "list", "--porcelain"]);
    let _stop = Cleanup(&r, false);
    let v = r.json(
        false,
        &["status", "--at=HEAD~1", "--run", "--wait", "a.test.mjs"],
        3,
    );
    assert_eq!(v["files"][0]["at"]["state"], "not comparable", "{v:?}");
    let until = std::time::Instant::now() + std::time::Duration::from_secs(8);
    while r.git(&["worktree", "list", "--porcelain"]) != initial {
        assert!(
            std::time::Instant::now() < until,
            "failed checkout was not reaped"
        );
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
#[test]
fn wait_after_stop_uses_only_the_former_keys() {
    let run = |ts| {
        let r = Repo::pair(PASS, FAIL);
        let _stop = Cleanup(&r, ts);
        r.start(ts);
        r.json(
            ts,
            &["status", "--at=HEAD~1", "--run", "--wait", "a.test.mjs"],
            0,
        );
        r.output(ts, &["stop", "--at", "HEAD~1"], 0);
        let v = r.json(ts, &["status", "--at=HEAD~1", "--wait", "a.test.mjs"], 0);
        assert_eq!(v["counts"]["pass -> fail"], 1);
        active_json(&v)
    };
    compare_live(run);
}
mod estimate;
mod provenance;
mod regressions;
