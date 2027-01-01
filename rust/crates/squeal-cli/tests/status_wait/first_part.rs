//! 032-1362. After an edit its own tests are listed and run before the rest. A
//! status that names them has its answer then. The runner of a second project
//! is stopped here, so the rest is not listed before it goes on.
use super::{
    Repo,
    boundary::spawn_via,
    relay::{CHECKPOINT, Relay},
};
use squeal_daemon::{
    launch,
    socket::{self, Request},
};
use squeal_json::{Value, parse};
use std::{
    fs,
    process::Command,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};

const X: &str = "x.test.mjs";
const PASS: &str = "import test from 'node:test'; test('works',()=>{});";
const FAIL: &str = "import test from 'node:test'; test('works',()=>{throw Error('no')});";
const OTHERS: &str = "Squeal still lists the other test files; this says nothing of them.";

fn until(mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done() {
        assert!(Instant::now() < end);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn put(r: &Repo, path: &str, text: &str) {
    fs::write(r.root.join(path), text).unwrap();
}

struct Listing {
    r: Repo,
    daemon: std::process::Child,
}
impl Listing {
    /// The daemon starts again with this content of `x`, whose run is open.
    fn new(x: &str) -> Self {
        let r = Repo::new();
        let config = r#"{"nodeTest":[{"name":"app","include":["*.test.mjs"]},
            {"name":"other","include":["*.spec.mjs"]}],
            "coverage":{"enabled":false},"lint":{"enabled":false}}"#;
        put(&r, "squeal.config.json", config);
        for n in 0..210 {
            put(&r, &format!("wide{n:03}.test.mjs"), PASS);
        }
        put(&r, "y.test.mjs", PASS);
        put(&r, "z.spec.mjs", PASS);
        put(&r, "lib.mjs", "");
        r.git(&["add","."]); r.git(&["commit","-qm","initial"]);
        let mut daemon = r.start();
        r.status(&["--wait=30000", X], 0);
        r.stop();
        daemon.wait().unwrap();
        let (started, done) = (r.home.join("started"), r.home.join("done"));
        let wait = format!(
            "import fs from 'node:fs';fs.writeFileSync({started:?},'');\
             while(!fs.existsSync({done:?}))await new Promise(r=>setTimeout(r,5));"
        );
        put(&r, X, &(wait + x));
        let daemon = r.start();
        until(|| started.exists());
        let l = Self { r, daemon };
        l.signal("-STOP");
        l
    }
    fn end_run(&self) {
        fs::write(self.r.home.join("done"), "").unwrap();
    }
    fn seen(&self) -> Value {
        let end = Instant::now() + Duration::from_secs(10);
        let layout = self.r.layout().unwrap();
        let owner = socket::ping(&layout, end).unwrap();
        let call = |r| socket::call(&layout, &owner, &r, end).unwrap().unwrap();
        let id = squeal_store::layout::worktree_id_for(&self.r.root).unwrap();
        let stats = call(Request::Stats);
        let registration = launch::registration(&stats, &owner.incarnation, &id);
        call(Request::Status {
            root: self.r.root.clone(),
            registration: registration.unwrap().unwrap(),
            files: true,
        })
    }
    /// To the runner of the second project.
    fn signal(&self, signal: &str) {
        let pid = self.seen()["hostPids"][1].as_i64().unwrap().to_string();
        let kill = Command::new("/bin/kill").args([signal, &pid]).status();
        assert!(kill.unwrap().success());
    }
    fn lists(&self) -> bool {
        self.seen()["observation"]["ready"].as_bool() == Some(false)
    }
    /// The exit code, the JSON and the lines beside it.
    fn ask(&self, args: &[&str]) -> (i32, Value, String) {
        let mut cmd = self.r.cmd(env!("CARGO_BIN_EXE_squeal"));
        let out = cmd.args(["status", "--json"]).args(args).output().unwrap();
        let text = String::from_utf8(out.stdout).unwrap();
        let lines = String::from_utf8(out.stderr).unwrap();
        (out.status.code().unwrap(), parse(&text).unwrap(), lines)
    }
    fn whole(mut self) {
        self.signal("-CONT");
        until(|| !self.lists());
        self.r.stop();
        self.daemon.wait().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_named_test_has_its_answer_before_the_rest_is_listed() {
    for (text, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
        let l = Listing::new(text);
        // A wait that began before the result ends with it.
        let (got, v, lines) = std::thread::scope(|s| {
            let asks = s.spawn(|| l.ask(&["--wait=20000", X]));
            std::thread::sleep(Duration::from_millis(500));
            assert!(!asks.is_finished(), "{:?}", asks.join());
            l.end_run();
            asks.join().unwrap()
        });
        let sel = &v["selection"];
        assert_eq!(
            (got, &sel["result"]),
            (code, &result.into()),
            "{sel} {lines}"
        );
        assert_eq!(sel["outcome"], "settled");
        assert_eq!(sel["othersListed"].as_bool(), Some(false));
        assert_eq!(sel["testFiles"].as_array().map(Vec::len), Some(1));
        assert!(lines.contains(OTHERS), "{lines}");
        assert!(l.lists());
        // So has a question without a wait, again and again.
        for _ in 0..2 {
            let (got, v, lines) = l.ask(&[X]);
            assert_eq!(got, code, "{} {lines}", v["selection"]);
            assert!(lines.contains(OTHERS), "{lines}");
        }
        // It says nothing of any other file.
        for args in [
            &["y.test.mjs"][..],
            &["none.mjs"],
            &["."],
            &[X, "y.test.mjs"],
            &["y.test.mjs"],
        ] {
            let (got, v, lines) = l.ask(args);
            assert_eq!(got, 3, "{args:?} {lines}");
            assert_eq!(v["selection"]["result"], "none");
            assert!(v["selection"]["othersListed"].is_null());
        }
        // The time of these ran out. The next question right after them has its answer.
        let (got, v, lines) = l.ask(&[X]);
        assert_eq!(got, code, "{} {lines}", v["selection"]);
        // Until the rest is listed the answer is still the early one.
        l.signal("-CONT");
        until(|| !l.lists());
        let (got, v, lines) = l.ask(&["--wait=20000", X]);
        assert_eq!(got, code, "{lines}");
        assert!(v["selection"]["othersListed"].is_null() && !lines.contains(OTHERS));
        l.whole();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_after_the_answer_ends_it() {
    let l = Listing::new(PASS);
    l.end_run();
    assert_eq!(l.ask(&["--wait=20000", X]).0, 0);
    put(&l.r, "wide003.test.mjs", FAIL);
    let (code, v, lines) = l.ask(&["--wait=1500", X]);
    assert_eq!(code, 3, "{} {lines}", v["selection"]);
    put(&l.r, X, FAIL);
    let (code, v, lines) = l.ask(&[X]);
    assert_eq!(code, 3, "{} {lines}", v["selection"]);
    l.signal("-CONT");
    let (code, _, lines) = l.ask(&["--wait=20000", X]);
    assert_eq!(code, 1, "{lines}");
    l.whole();
}

/// The edit lands when the daemon has answered and the command has read the results.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_while_the_answer_is_made_ends_it() {
    for (path, text) in [("lib.mjs", "throw Error('no');"), (X, FAIL)] {
        let l = Listing::new(&format!("import './lib.mjs';{PASS}"));
        l.end_run();
        assert_eq!(l.ask(&["--wait=20000", X]).0, 0);
        let once = AtomicBool::new(false);
        let file = l.r.root.join(path);
        let relay = Relay::new(&l.r, move |seen| {
            if seen.tag == CHECKPOINT && !once.swap(true, Ordering::AcqRel) {
                fs::write(&file, text).unwrap();
                std::thread::sleep(Duration::from_millis(300));
            }
            false
        });
        let (child, _) = spawn_via(&l.r, &relay, &["--wait=1500", X]);
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        // Its next answer can have come already: the edited test runs first again.
        let v = parse(&text).unwrap();
        assert_ne!(out.status.code(), Some(0), "{path}: {}", v["selection"]);
        l.whole();
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn review267_commit_and_named() {
    use super::queue::hook;
    use std::{os::unix::fs::PermissionsExt,thread};
    for first in [true,false] {for path in [X,"lib.mjs"] {
        let l=Listing::new(&format!("import './lib.mjs';{PASS}"));
        l.end_run();
        let (c,v,_)=l.ask(&["--wait=20000",X]);
        assert_eq!(c,0); assert_eq!(v["selection"]["othersListed"].as_bool(),Some(false));
        let r=&l.r;
        let ask=|| l.ask(&["--wait=2500", X]);
        let cmd=|| hook(r,"review267","post-tool-batch","PostToolBatch");
        let session=hook(r,"review267","session-start","SessionStart");
        println!("REGISTER {}",session.len());
        if first {l.signal("-CONT"); until(|| !l.lists()); thread::sleep(Duration::from_millis(600));}
        let arm=if first{"own"}else{"query"}; fs::write(r.home.join(arm),"").unwrap();
        let fired=||r.home.join("fired").exists();
        let watch=||{let end=Instant::now()+Duration::from_millis(750);while !fired() && Instant::now()<end {thread::sleep(Duration::from_millis(2));}};
        let commit=||r.git(&["commit","--allow-empty","-qm","move"]);
        let edit=||put(r,path,if path==X{FAIL}else{"throw Error('new content');"});
        let t=Instant::now();
        let (code,v,lines)=thread::scope(|s|{
            if first {commit();}
            let (h,a)=if first {
                let h=s.spawn(cmd); watch(); (h,s.spawn(ask))
            } else {
                let a=s.spawn(ask); watch();commit();(s.spawn(cmd),a)
            };
            thread::sleep(Duration::from_millis(28));
            let active=(!a.is_finished(),!h.is_finished());println!("GATED {arm} {} {active:?}",fired());
            edit();let at=t.elapsed();let speech=h.join().unwrap();let reply=a.join().unwrap();
            println!("OVERLAP first={first} path={path} active={active:?} at={at:?} status={} message={speech} trace={:?}",reply.0,fs::read_to_string(r.home.join("trace")));
            if active.0 {assert_ne!(reply.0,0,"{}",reply.1["selection"]);}
            reply
        });
        println!("REPLY {code} {} {lines}",v["selection"]["result"]);
        if !first {l.signal("-CONT");}let (c,v,lines)=l.ask(&["--wait=30000",X]);println!("AFTER {first} {path} {c} {} {lines}",v["selection"]["result"]);assert_eq!(c,1);l.whole();
    }}
}
