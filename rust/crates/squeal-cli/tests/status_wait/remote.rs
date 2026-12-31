use super::*;

fn dormant(r: Repo, planning: &str) -> Repo {
    let path = crate::daemon::remote::configure(&r.root, &r.home, planning);
    let started = r
        .cmd(env!("CARGO_BIN_EXE_squeal"))
        .env("PATH", path)
        .arg("start")
        .output()
        .unwrap();
    assert!(started.status.success(), "{started:?}");
    r
}

#[test]
fn a_cold_named_wait_wakes_before_discovery() {
    let r = dormant(Repo::new(), "local");
    let verdict = r.status(&["--wait=15000", "x.test.mjs"], 0);
    assert!(r.home.join("ssh.log").exists());
    assert_eq!(verdict["selection"]["result"], "pass");
    assert_eq!(verdict["testFilesListed"].as_bool(), Some(true));
}

#[test]
fn an_awake_remote_gets_time_to_confirm_a_stored_result() {
    let r = guard::configure_lookup();
    fs::write(r.home.join("slow-list"), "").unwrap();
    let r = dormant(r, "remote");
    let file = r.root.join("x.test.mjs");
    fs::write(
        &file,
        "import test from 'node:test'; test('edit',()=>{throw Error('broken')});",
    )
    .unwrap();
    let fail = r.status(&["--wait=15000", "x.test.mjs"], 1);
    assert_eq!(fail["selection"]["result"], "fail");
    fs::write(&file, "import test from 'node:test'; test('edit',()=>{});").unwrap();
    let pass = r.status(&["--wait=15000", "x.test.mjs"], 0);
    assert_eq!(pass["selection"]["result"], "pass");
    assert!(pass["revision"].as_i64().unwrap() > fail["revision"].as_i64().unwrap());

    // A compact read compares the saved publication with disk. It should
    // not need another full routed walk, even with a long deadline.
    let listings = r.home.join("listings");
    let before = fs::metadata(&listings).unwrap().len();
    let text = r.run(&["status", "--wait=10000", "--full", "x.test.mjs"], 0);
    assert_eq!(fs::metadata(listings).unwrap().len(), before);
    assert!(text.contains("each with a current result"), "{text}");
    assert!(!text.contains("no verdict"), "{text}");

    // The stored pass alone is still insufficient if the real deadline wins.
    fs::write(
        &file,
        "import test from 'node:test'; test('new',()=>{throw Error('new')});",
    )
    .unwrap();
    let short = r.status(&["--wait=250", "x.test.mjs"], 3);
    assert_eq!(short["selection"]["outcome"], "timeout");
    assert_eq!(short["selection"]["result"], "none");
}

#[test]
fn snapshots_and_unrelated_paths_leave_the_remote_dormant() {
    let r = dormant(Repo::new(), "local");
    let log = r.home.join("ssh.log");
    let plain = r.status(&[], 0);
    assert_eq!(plain["daemon"]["state"], "alive");
    assert_eq!(plain["outstanding"][0]["standing"]["kind"], "listing");
    let snapshot = r.status(&["x.test.mjs"], 3);
    assert_eq!(snapshot["remoteState"], "dormant");
    assert_eq!(snapshot["testFilesListed"].as_bool(), Some(false));
    assert_eq!(snapshot["selection"]["outcome"], "snapshot");
    r.status(&["--wait=500", "README.md"], 3);
    assert!(!log.exists());
    r.status(&["--wait=300"], 0);
    assert!(!log.exists());
}

/// Nothing runs by itself beside a dormant remote, so its known queue ends the wait.
#[test]
fn a_pathless_wait_beside_a_dormant_remote_is_quiet() {
    let r = dormant(Repo::new(), "local");
    r.status(&["--wait=15000", "x.test.mjs"], 0);
    // The daemon closes the wait's request a moment after its result. One that
    // is still open would wake the remote for the next daemon.
    let end = Instant::now() + Duration::from_secs(15);
    while !r.status(&[], 0)["pendingRetries"].is_null() {
        assert!(Instant::now() < end, "the request stays open");
        std::thread::sleep(Duration::from_millis(20));
    }
    r.stop();
    let r = dormant(r, "local");
    let v = r.status(&["--wait=20000"], 0);
    assert_eq!(v["remoteState"], "dormant", "{v}");
    assert_eq!(v["testFileCounts"]["current"], Value::Int(1), "{v}");
    assert_eq!(v["wait"]["outcome"], "quiet", "{v}");
    assert!(v["queueUnknown"].is_null(), "{v}");
}

/// Commands reach a stand-in machine, unless the file `lost` is there.
const SSH: &str = r#"#!/bin/sh
set -eu
[ ! -f "$HOME/lost" ] || exit 255
for cmd; do :; done
export HOME="$HOME/there"
mkdir -p "$HOME"
cd "$HOME"
case "$cmd" in *" runner-host "*)
  tree=$(printf '%s' "$cmd" | tr -d "'" | sed -n 's/.* runner-host \([^ ]*\) .*/\1/p')
  mkdir -p "$tree"
  [ -d "$tree/.git" ] || git -C "$tree" init -q -b "$(cat ../branch)" ;;
esac
exec sh -c "$cmd"
"#;

/// A Vitest project whose tests all run on the stand-in machine.
fn stand_in(r: &Repo, when_lost: &str, planning: &str) {
    let at = |name: &str| r.home.join(name);
    for (name, text) in [
        (".gitignore", "node_modules/\n.tmp/\n"),
        ("package.json", r#"{"type":"module"}"#),
        (
            "vitest.config.mjs",
            "export default {test:{cache:false,include:['*.test.mjs']}};",
        ),
        (
            "squeal.config.json",
            r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-only"}}"#,
        ),
    ] {
        fs::write(r.root.join(name), text).unwrap();
    }
    for of in [&r.root, &r.home] {
        fs::create_dir_all(of.join("node_modules")).unwrap();
        let vitest = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest");
        let _ = std::os::unix::fs::symlink(vitest, of.join("node_modules/vitest"));
    }
    let git = |args: &[&str]| {
        let id = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
        let out = r.cmd("git").args(id).args(args).output().unwrap();
        assert!(out.status.success(), "{out:?}");
        out.stdout
    };
    git(&["add", "-A"]);
    git(&["commit", "-qm", "files"]);
    fs::write(at("branch"), git(&["branch", "--show-current"])).unwrap();
    fs::create_dir_all(at("bin")).unwrap();
    fs::write(at("bin/ssh"), SSH).unwrap();
    let all = std::os::unix::fs::PermissionsExt::from_mode(0o700);
    fs::set_permissions(at("bin/ssh"), all).unwrap();
    let pool = squeal_json::object! {
        "target"=>"fake", "start"=>"eager", "runners"=>squeal_json::array!["vitest"],
        "lanes"=>"all", "planning"=>planning, "environmentMode"=>"remote-key",
        "whenLost"=>when_lost, "diskCheck"=>squeal_json::object!{"enabled"=>false}
    };
    let root = r.root.to_str().unwrap();
    let pools = squeal_json::object! {"repositories"=>squeal_json::object!{root=>pool}};
    fs::create_dir_all(at(".config/squeal")).unwrap();
    fs::write(
        at(".config/squeal/pools.json"),
        squeal_json::to_string(&pools),
    )
    .unwrap();
}

/// 032-1278: a test that reads the Git settings has its result only from the
/// machine. A wait while that was lost left every later one without a try.
#[test]
#[ignore = "requires pnpm install"]
fn each_wait_asks_a_lost_machine_again_and_runs_nothing_here_for_it() {
    // Beside a lost machine that also lists the files, `not-run` has no file to ask for.
    for (when_lost, planning) in [("local", "remote"), ("not-run", "local")] {
        println!("whenLost {when_lost}");
        let r = Repo::new();
        let at = |name: &str| r.home.join(name);
        let body = |edit: &str| {
            let text = format!(
                "import {{it}} from 'vitest';import fs from 'node:fs';it('x',()=>{{fs.readFileSync('.git/config');\
                 const here=process.cwd()==='{root}';if(!here)fs.writeFileSync('{home}/host',String(process.ppid));\
                 fs.appendFileSync('{home}/runs',here?'here ':'away ')}});//{edit}\n",
                root = r.root.display(),
                home = r.home.display()
            );
            fs::write(r.root.join("a.test.mjs"), text).unwrap();
        };
        fs::remove_file(r.root.join("x.test.mjs")).unwrap();
        body("");
        stand_in(&r, when_lost, planning);
        r.run(&["start"], 0);

        let wait = |code| {
            let start = Instant::now();
            let v = r.status(&["--wait=30000", "a.test.mjs"], code);
            println!("{:?} {}", start.elapsed(), v["selection"]);
            v["selection"]["testFiles"][0].clone()
        };
        let runs = || fs::read_to_string(at("runs")).unwrap();
        wait(0);
        // The first run shows what the test looks at, so a second one can follow.
        let before = runs();
        assert!(!before.contains("here "), "{before}");

        // The connection ends, and an edit follows.
        let lose = |edit: &str| {
            fs::write(at("lost"), "").unwrap();
            let host = fs::read_to_string(at("host")).unwrap();
            let killed = Command::new("/bin/kill").args(["-9", &host]).status();
            assert!(killed.unwrap().success());
            body(edit);
        };
        lose("edit");
        let local = when_lost == "local";
        let mut told = String::new();
        for i in 0..4 {
            let file = wait(3);
            if i == 0 {
                told = runs();
                assert_eq!(told.contains("here "), local, "{told}");
            }
            // No other run here, however often somebody waits.
            assert_eq!(runs(), told, "wait {i}: {file}");
            let reason = file["reason"].as_str().unwrap();
            // The first wait can find the run of the edit done, and ask nobody.
            let why = match i {
                0 => "passed",
                _ => "passed here and was not saved, as the machine that runs it was not reached",
            };
            assert_eq!(reason.contains(why), local, "{reason}");
        }
        // It is back, and the next wait has its verdict from there.
        fs::remove_file(at("lost")).unwrap();
        let file = wait(0);
        assert_eq!(file["state"], "current", "{file}");
        let after = runs();
        let new = after.strip_prefix(&told).unwrap();
        assert!(new.starts_with("away ") && !new.contains("here "), "{new}");

        // Somebody who asks for a run gets one, also here.
        if local {
            lose("edit again");
            wait(3);
            let told = runs();
            assert!(told.ends_with("here "), "{told}");
            r.run(&["retry", "a.test.mjs"], 0);
            let end = Instant::now() + Duration::from_secs(20);
            while runs() != format!("{told}here ") {
                assert!(Instant::now() < end, "{}", runs());
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// 032-1262: each run makes a folder with a new name on the machine, so none is
/// saved. The machine was reached, and no wait asks for the same run again.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_says_what_a_run_saw_that_no_key_can_hold() {
    let r = Repo::new();
    fs::remove_file(r.root.join("x.test.mjs")).unwrap();
    let runs = r.home.join("runs");
    let text = format!(
        "import {{it}} from 'vitest';import fs from 'node:fs';it('x',()=>{{fs.appendFileSync('{}','x');\
         const d='.tmp/s-'+Math.random();if(fs.existsSync(d))throw Error('found');\
         fs.mkdirSync(d,{{recursive:true}});fs.rmdirSync(d)}});\n",
        runs.display()
    );
    fs::write(r.root.join("a.test.mjs"), text).unwrap();
    stand_in(&r, "not-run", "remote");
    r.run(&["start"], 0);
    let count = || fs::read(&runs).map_or(0, |b| b.len());
    let wait = || {
        let v = r.status(&["--wait=30000", "a.test.mjs"], 3);
        println!("{}", v["selection"]);
        let file = &v["selection"]["testFiles"][0];
        assert_eq!(file["lastRun"]["result"], "passed", "{file}");
        assert_eq!(file["lastRun"]["saved"].as_bool(), Some(false), "{file}");
        file["reason"].as_str().unwrap().to_owned()
    };
    let first = wait();
    assert_eq!(count(), 2);
    let why = "ran, nothing recorded: its result is not saved, as each run makes files or folders";
    assert!(first.starts_with(why), "{first}");
    assert!(
        first.ends_with(", passed, which is not a saved result"),
        "{first}"
    );
    for _ in 0..2 {
        assert_eq!(wait(), first);
    }
    assert_eq!(count(), 2);
    // Somebody who asks for a run gets one.
    r.run(&["retry", "a.test.mjs"], 0);
    let end = Instant::now() + Duration::from_secs(20);
    while count() < 3 {
        assert!(Instant::now() < end, "no run");
        std::thread::sleep(Duration::from_millis(50));
    }
    assert_eq!(wait(), first);
    assert_eq!(count(), 3);
}
