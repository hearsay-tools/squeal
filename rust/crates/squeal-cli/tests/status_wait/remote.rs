use super::*;
use std::os::unix::fs::PermissionsExt;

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

/// 032-1439: the daemon notes that its remote sleeps when the wait has looked
/// for that, also after its short first look. Nothing lists until the wait wakes
/// the remote, and the one call that waits for the list had the whole wait.
#[test]
fn a_remote_that_is_told_to_sleep_during_the_long_look_is_woken() {
    let r = dormant(Repo::new(), "local");
    let out = told_late(&r, &r.home, 15_000);
    let text = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(asked(&r) > 0);
}

/// The daemon has the wake and lists. Its word for that alone does not come, and
/// the wait has its answer without it.
#[test]
fn a_wake_that_the_daemon_does_not_confirm_holds_no_answer() {
    use relay::{Instead, Relay};
    let r = dormant(Repo::new(), "local");
    let hold = Duration::from_secs(12);
    let relay = Relay::replying(&r, move |call, _| {
        if !call.body.contains("[\"wake\"]") {
            return None;
        }
        Some(Instead::Hold(hold))
    });
    let began = Instant::now();
    let out = told_late(&r, &relay.runtime(), 15_000);
    let took = began.elapsed();
    let text = String::from_utf8_lossy(&out.stdout);
    let wakes = (relay.calls().iter())
        .filter(|c| c.body.contains("[\"wake\"]"))
        .count();
    assert_eq!(wakes, 1);
    assert_eq!(out.status.code(), Some(0), "{text}");
    assert!(took < hold, "{took:?}: {text}");
    assert!(out.stderr.is_empty() || !String::from_utf8_lossy(&out.stderr).contains("wake"));
}

/// A wait that finds no note of the remote, until 2 s have gone.
fn told_late(r: &Repo, runtime: &std::path::Path, ms: u32) -> std::process::Output {
    let db = rusqlite::Connection::open(r.root.join(".git/squeal/store.sqlite")).unwrap();
    db.busy_timeout(Duration::from_secs(5)).unwrap();
    let key = "substr(key,1,15)='remote-summary:'";
    let note = format!("SELECT key,value FROM meta WHERE {key}");
    let note = || db.query_row(&note, [], |r| Ok((r.get(0)?, r.get(1)?)));
    let end = Instant::now() + Duration::from_secs(10);
    let (name, told): (String, String) = loop {
        match note() {
            Ok(row) => break row,
            Err(e) => assert!(Instant::now() < end, "{e}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(told.contains("dormant"), "{told}");
    db.execute(&format!("DELETE FROM meta WHERE {key}"), [])
        .unwrap();
    let mut wait = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    wait.env("XDG_RUNTIME_DIR", runtime);
    wait.args(["status", "--json", &format!("--wait={ms}"), "x.test.mjs"]);
    let wait = std::thread::spawn(move || wait.output().unwrap());
    std::thread::sleep(Duration::from_secs(2));
    assert!(note().is_err(), "the daemon told it again");
    assert!(!r.home.join("ssh.log").exists());
    let row = [&name, &told];
    db.execute("INSERT INTO meta(key,value) VALUES(?,?)", row)
        .unwrap();
    wait.join().unwrap()
}

/// Every connection to the machine starts with one call of `ssh`.
fn asked(r: &Repo) -> usize {
    let log = fs::read_to_string(r.home.join("ssh.log")).unwrap_or_default();
    log.lines().count()
}

/// 032-1282: nothing could be listed, as the machine did not answer. Each wait
/// asks it once, not only the time of its next try.
#[test]
fn a_wait_or_a_run_asks_a_machine_that_is_back() {
    for run in [false, true] {
        let r = Repo::new();
        fs::write(r.home.join("gone"), "").unwrap();
        let r = dormant(r, "remote");
        for n in 1..=3 {
            let none = r.status(&["--wait=10000", "x.test.mjs"], 3);
            assert_eq!(none["testFilesListed"].as_bool(), Some(false), "{none}");
            assert_eq!(asked(&r), n);
        }
        fs::remove_file(r.home.join("gone")).unwrap();
        if run {
            r.run(&["run", "tests", "--wait=15000", "x.test.mjs"], 0);
        } else {
            let verdict = r.status(&["--wait=15000", "x.test.mjs"], 0);
            assert_eq!(verdict["selection"]["result"], "pass", "{verdict}");
        }
    }
}

/// It has answered: its Node is another one. A wait does not start
/// another host there for the same answer, and a run does.
#[test]
fn a_wait_does_not_ask_a_machine_that_refused() {
    let r = Repo::new();
    let paths = std::env::var_os("PATH").unwrap();
    let mut nodes = std::env::split_paths(&paths).map(|dir| dir.join("node"));
    let node = nodes.find(|path| path.is_file()).unwrap();
    let older = r.home.join("older");
    fs::create_dir(&older).unwrap();
    let says = older.join("says.cjs");
    let text = "Object.defineProperty(process,'version',{value:'v22.99.0'});";
    fs::write(&says, text).unwrap();
    let text = format!(
        "#!/bin/sh\nexec '{}' --require '{}' \"$@\"\n",
        node.display(),
        says.display()
    );
    fs::write(older.join("node"), text).unwrap();
    fs::set_permissions(older.join("node"), fs::Permissions::from_mode(0o700)).unwrap();
    let r = dormant(r, "remote");
    let wait = || r.status(&["--wait=10000", "x.test.mjs"], 3);
    let first = wait();
    let remote = first["remote"].as_str().unwrap_or_default();
    assert!(remote.contains("refused"), "{first}");
    let before = asked(&r);
    for _ in 0..3 {
        wait();
        assert_eq!(asked(&r), before);
    }
    let mut run = r.cmd(env!("CARGO_BIN_EXE_squeal"));
    let run = run.args(["run", "tests", "--wait=3000", "x.test.mjs"]);
    assert!(!run.output().unwrap().status.success());
    assert!(asked(&r) > before);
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

/// Commands reach a stand-in machine, unless the file `lost` is there. The file `node`
/// names the folder of another Node that it has.
const SSH: &str = r#"#!/bin/sh
set -eu
echo >> "$HOME/asked"
[ ! -f "$HOME/lost" ] || exit 255
for cmd; do :; done
case "$cmd" in *" runner-host "*) echo >> "$HOME/hosts" ;; esac
[ ! -f "$HOME/node" ] || export PATH="$(cat "$HOME/node"):$PATH"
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

/// A repository with a machine for its tests, before the daemon starts. `a.test.mjs`
/// reads the Git settings, so it has its result only from there.
pub(super) struct Away(pub(super) Repo);
impl std::ops::Deref for Away {
    type Target = Repo;
    fn deref(&self) -> &Repo {
        &self.0
    }
}
impl Away {
    pub(super) fn new(when_lost: &str, planning: &str) -> Self {
        println!("whenLost {when_lost}");
        let r = Self(Repo::new());
        fs::remove_file(r.root.join("x.test.mjs")).unwrap();
        r.body("");
        for (name, text) in [
            (".gitignore", "node_modules/\n"),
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
        fs::write(r.at("branch"), git(&["branch", "--show-current"])).unwrap();
        fs::create_dir_all(r.at("bin")).unwrap();
        fs::write(r.at("bin/ssh"), SSH).unwrap();
        let all = std::os::unix::fs::PermissionsExt::from_mode(0o700);
        fs::set_permissions(r.at("bin/ssh"), all).unwrap();
        let pool = squeal_json::object! {
            "target"=>"fake", "start"=>"eager", "runners"=>squeal_json::array!["vitest"],
            "lanes"=>"all", "planning"=>planning, "environmentMode"=>"remote-key",
            "whenLost"=>when_lost, "diskCheck"=>squeal_json::object!{"enabled"=>false}
        };
        let root = r.root.to_str().unwrap();
        let pools = squeal_json::object! {"repositories"=>squeal_json::object!{root=>pool}};
        fs::create_dir_all(r.at(".config/squeal")).unwrap();
        fs::write(
            r.at(".config/squeal/pools.json"),
            squeal_json::to_string(&pools),
        )
        .unwrap();
        r
    }
    fn at(&self, name: &str) -> PathBuf {
        self.home.join(name)
    }
    fn body(&self, edit: &str) {
        let text = format!(
            "import {{it}} from 'vitest';import fs from 'node:fs';it('x',()=>{{fs.readFileSync('.git/config');\
             const here=process.cwd()==='{root}';if(!here)fs.writeFileSync('{home}/host',String(process.ppid));\
             fs.appendFileSync('{home}/runs',here?'here ':'away ')}});//{edit}\n",
            root = self.root.display(),
            home = self.home.display()
        );
        fs::write(self.root.join("a.test.mjs"), text).unwrap();
    }
    /// The connection ends, and an edit follows.
    fn cut(&self, edit: &str) {
        let host = fs::read_to_string(self.at("host")).unwrap();
        let killed = Command::new("/bin/kill").args(["-9", &host]).status();
        assert!(killed.unwrap().success());
        self.body(edit);
    }
    fn wait(&self, code: i32) -> Value {
        let start = Instant::now();
        let v = self.status(&["--wait=30000", "a.test.mjs"], code);
        println!("{:?} {}", start.elapsed(), v["selection"]);
        v["selection"]["testFiles"][0].clone()
    }
    fn runs(&self) -> String {
        fs::read_to_string(self.at("runs")).unwrap_or_default()
    }
}

/// 032-1278: a test that reads the Git settings has its result only from the
/// machine. A wait while that was lost left every later one without a try.
#[test]
#[ignore = "requires pnpm install"]
fn each_wait_asks_a_lost_machine_again_and_runs_nothing_here_for_it() {
    // Beside a lost machine that also lists the files, `not-run` has no file to ask for.
    for (when_lost, planning) in [("local", "remote"), ("not-run", "local")] {
        let r = Away::new(when_lost, planning);
        r.run(&["start"], 0);

        r.wait(0);
        // The first run shows what the test looks at, so a second one can follow.
        let before = r.runs();
        assert!(!before.contains("here "), "{before}");

        let lose = |edit: &str| {
            fs::write(r.at("lost"), "").unwrap();
            r.cut(edit);
        };
        lose("edit");
        let local = when_lost == "local";
        let mut told = String::new();
        for i in 0..4 {
            let file = r.wait(3);
            if i == 0 {
                told = r.runs();
                assert_eq!(told.contains("here "), local, "{told}");
            }
            // No other run here, however often somebody waits.
            assert_eq!(r.runs(), told, "wait {i}: {file}");
            let reason = file["reason"].as_str().unwrap();
            // The first wait can find the run of the edit done, and ask nobody.
            let why = match i {
                0 => "passed",
                _ => "passed here and was not saved, as the machine that runs it was not reached",
            };
            assert_eq!(reason.contains(why), local, "{reason}");
        }
        // It is back, and the next wait has its verdict from there.
        fs::remove_file(r.at("lost")).unwrap();
        let file = r.wait(0);
        assert_eq!(file["state"], "current", "{file}");
        let after = r.runs();
        let new = after.strip_prefix(&told).unwrap();
        assert!(new.starts_with("away ") && !new.contains("here "), "{new}");

        // Somebody who asks for a run gets one, also here.
        if local {
            lose("edit again");
            r.wait(3);
            let told = r.runs();
            assert!(told.ends_with("here "), "{told}");
            r.run(&["retry", "a.test.mjs"], 0);
            let end = Instant::now() + Duration::from_secs(20);
            while r.runs() != format!("{told}here ") {
                assert!(Instant::now() < end, "{}", r.runs());
                std::thread::sleep(Duration::from_millis(50));
            }
        }
    }
}

/// A machine that answers and does not take the file is not lost: no wait asks it again.
#[test]
#[ignore = "requires pnpm install and SQUEAL_PEER_NODE"]
fn waits_leave_a_machine_that_refuses_alone() {
    let peer = PathBuf::from(std::env::var_os("SQUEAL_PEER_NODE").unwrap());
    for (when_lost, planning) in [("local", "remote"), ("not-run", "local")] {
        let r = Away::new(when_lost, planning);
        fs::write(
            r.root.join("b.test.mjs"),
            "import {it} from 'vitest';it('b',()=>{});",
        )
        .unwrap();
        r.run(&["start"], 0);
        let count = |name: &str| fs::read_to_string(r.at(name)).unwrap().len();
        let asked = || count("asked");
        let refuses = |file: &Value| {
            let reason = file["reason"].as_str().unwrap();
            assert!(reason.contains("remote fake refused (Node v"), "{reason}");
            assert!(!reason.contains("reach"), "{reason}");
        };
        r.wait(0);

        // It gets another Node. The first wait can find the run of the edit done.
        let node = peer.parent().unwrap().to_str().unwrap();
        fs::write(r.at("node"), node).unwrap();
        r.cut("edit");
        r.wait(3);
        r.wait(3);
        let line = r.status(&[], 0)["remote"].to_string();
        assert!(line.contains(": refused (Node v"), "{line}");
        let told = (asked(), r.runs());
        assert_eq!(told.1.contains("here "), when_lost == "local", "{told:?}");
        for i in 0..3 {
            let file = r.wait(3);
            assert_eq!((asked(), r.runs()), told, "wait {i}: {file}");
            refuses(&file);
        }

        // Lost since then, as a request for another file finds. Now each wait asks.
        fs::write(r.at("lost"), "").unwrap();
        r.run(&["retry", "b.test.mjs"], 0);
        let end = Instant::now() + Duration::from_secs(20);
        while !(r.status(&[], 0)["remote"].to_string()).contains(": unreachable") {
            assert!(Instant::now() < end, "{}", r.status(&[], 0)["remote"]);
            std::thread::sleep(Duration::from_millis(50));
        }
        for i in 0..2 {
            let before = asked();
            let file = r.wait(3);
            assert!(asked() > before, "wait {i}: {file}");
            assert_eq!(r.runs(), told.1, "wait {i}: {file}");
        }

        // It is back with its Node: one more try, and that is an answer.
        fs::remove_file(r.at("lost")).unwrap();
        let hosts = count("hosts");
        refuses(&r.wait(3));
        assert_eq!(count("hosts"), hosts + 1);
        let before = asked();
        for i in 0..2 {
            let file = r.wait(3);
            assert_eq!(asked(), before, "wait {i}: {file}");
            refuses(&file);
        }
        assert_eq!(r.runs(), told.1);

        // With ours, it takes the file once somebody asks.
        fs::remove_file(r.at("node")).unwrap();
        r.run(&["retry", "a.test.mjs"], 0);
        assert_eq!(r.wait(0)["state"], "current");
    }
}
