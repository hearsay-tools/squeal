//! 032-1395: the result of a named test file counts while others land. In each
//! look here the counts of all files move, as when another result lands. So each
//! answer comes from the question about the named files alone, and each event comes
//! at a fixed step of the look.
use super::{
    Repo,
    boundary::spawn_via,
    guard::db,
    pace::{armed, finish, ready, release},
    relay::{Call, REFRESH, Relay, STATUS, Step},
};
use squeal_json::{Value, object, parse, to_string};
use std::{
    fs,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant},
};

const FILE: &str = "x.test.mjs";
const PASS: &str = "import test from 'node:test';import {n} from './m.mjs';
test('t',()=>{if(n!==1)throw Error('n is '+n)});\n";
const FAIL: &str = "import test from 'node:test';import {n} from './m.mjs';
import {appendFileSync} from 'node:fs';
test('t',()=>{appendFileSync('../ran','x');throw Error('red with '+n)});\n";

/// The file has run with this content, a new failure twice.
fn with(test: &str) -> Arc<Repo> {
    let r = ready();
    fs::write(r.root.join("m.mjs"), "export const n=1;\n").unwrap();
    fs::write(r.root.join(FILE), test).unwrap();
    r.status(&["--wait=20000", FILE], (test != PASS).into());
    if test != PASS {
        until("no second run", || {
            fs::read(r.home.join("ran")).unwrap().len() == 2
        });
        until("it does not end", || {
            let mut status = r.cmd(env!("CARGO_BIN_EXE_squeal"));
            let out = status.args(["status", "--json"]).output().unwrap();
            let v = parse(&String::from_utf8(out.stdout).unwrap()).unwrap();
            v["runsOpen"].as_i64() == Some(0)
        });
    }
    Arc::new(r)
}

struct Told {
    code: Option<i32>,
    v: Value,
    calls: Vec<Call>,
    why: String,
}
impl Told {
    fn selection(&self) -> &Value {
        &self.v["selection"]
    }
    fn own(&self) -> Vec<&Call> {
        self.calls.iter().filter(|c| c.own()).collect()
    }
    fn looks(&self) -> usize {
        let full = |c: &&Call| c.tag == STATUS || c.tag == REFRESH && !c.own();
        self.calls.iter().filter(full).count()
    }
    /// The look with the event did not count.
    fn again(&self) {
        assert!(self.looks() > 1, "{}", self.why);
    }
    fn ends(&self, code: i32, result: &str) {
        let why = &self.why;
        assert_eq!(self.code, Some(code), "{why}");
        assert_eq!(self.selection()["outcome"], "settled", "{why}");
        assert_eq!(self.selection()["result"], result, "{why}");
        let failures = self.selection()["verdict"]["failures"]["tests"].as_i64();
        assert_eq!(failures, Some(i64::from(code == 1)), "{why}");
    }
}

/// A wait of `ms` for these paths, with `event` once, at this step of a look.
fn wait(
    r: &Arc<Repo>,
    what: (u64, &[&str]),
    at: Step,
    event: impl Fn(&Repo) + Send + Sync + 'static,
) -> Told {
    wait_and(r, what, at, event, true)
}

/// `on`: others land also in the looks after that one.
fn wait_and(
    r: &Arc<Repo>,
    (ms, paths): (u64, &[&str]),
    at: Step,
    event: impl Fn(&Repo) + Send + Sync + 'static,
    on: bool,
) -> Told {
    let (here, due) = (r.clone(), AtomicBool::new(true));
    let calm = AtomicBool::new(false);
    let relay = Relay::crowded(r, move |step| {
        if step == Step::Before && !on && !due.load(Ordering::Acquire) {
            calm.store(true, Ordering::Release);
        }
        if step == at && due.swap(false, Ordering::AcqRel) {
            event(&here);
        }
        !calm.load(Ordering::Acquire)
    });
    let wait = format!("--wait={ms}");
    let (child, _) = spawn_via(r, &relay, &[&[&wait[..]], paths].concat());
    let mut told = ended(child, &relay);
    told.why = format!("{at:?} {}", told.why);
    told
}

fn ended(child: std::process::Child, relay: &Relay) -> Told {
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    let calls = relay.calls();
    Told {
        code,
        v,
        calls,
        why,
    }
}

fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        sleep(Duration::from_millis(5));
    }
}

/// The revision of the file's row, and what it waits for.
fn row(r: &Repo) -> (i64, Option<String>) {
    let sql = "SELECT revision,pending FROM test_file_keys WHERE path=?";
    let read = |row: &rusqlite::Row<'_>| Ok((row.get(0)?, row.get(1)?));
    db(r).query_row(sql, [FILE], read).unwrap()
}

fn edit(path: &'static str, text: &'static str) -> impl Fn(&Repo) + Send + Sync + 'static {
    move |r| fs::write(r.root.join(path), text).unwrap()
}

/// As `edit`, back once the store has it.
fn recorded(path: &'static str, text: &'static str) -> impl Fn(&Repo) + Send + Sync + 'static {
    move |r| {
        let (old, _) = row(r);
        edit(path, text)(r);
        until("no new revision", || row(r).0 != old);
    }
}

#[test]
fn a_named_result_counts_while_others_land() {
    for (test, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
        let told = wait(&with(test), (20_000, &[FILE]), Step::Asked, |_| ());
        told.ends(code, result);
        assert_eq!(told.looks(), 1, "{}", told.why);
        assert_eq!(told.own().len(), 1, "{}", told.why);
    }
}

#[test]
fn an_edit_of_the_named_file_is_no_pass() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let told = wait(&with(PASS), (20_000, &[FILE]), at, edit(FILE, FAIL));
        told.again();
        told.ends(1, "fail");
    }
}

/// The daemon compares the whole tree for its answer, so it sees this one before.
/// What comes after that answer has to be in the store.
#[test]
fn an_edit_of_its_import_is_no_pass() {
    const TWO: &str = "export const n=2;\n";
    for at in [Step::Before, Step::Proof, Step::Asked] {
        let told = wait(&with(PASS), (20_000, &[FILE]), at, edit("m.mjs", TWO));
        told.again();
        told.ends(1, "fail");
    }
    let event = recorded("m.mjs", TWO);
    let told = wait(&with(PASS), (20_000, &[FILE]), Step::Told, event);
    told.again();
    told.ends(1, "fail");
}

fn held(r: &Repo) {
    let id = squeal_store::layout::worktree_id_for(&r.root).unwrap();
    let held = object! {"v"=>1,"entries"=>vec![object!{
        "command"=>"c","token"=>"t","since"=>1,"until"=>9_000_000_000_000_i64,
        "child"=>Value::Null,"wrapper"=>Value::Null,"placement"=>"p","remoteMachineId"=>"m"
    }]};
    let row = (format!("command-hold:{id}"), to_string(&held));
    db(r).execute("INSERT INTO meta VALUES (?,?)", row).unwrap();
}

/// It is told once nothing else lands, and nothing starts under a hold.
#[test]
fn a_hold_that_begins_is_told() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let told = wait_and(&with(PASS), (20_000, &[FILE]), at, held, false);
        told.again();
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["outcome"], "on-hold", "{}", told.why);
    }
}

fn git(r: &Repo, args: &[&str]) {
    let who = ["-c", "user.name=T", "-c", "user.email=t@example.org"];
    let out = r.cmd("git").args(who).args(args).output().unwrap();
    assert!(
        out.status.success() || args[0] == "merge",
        "{args:?} {out:?}"
    );
}

/// No path that the test reads is part of it.
#[test]
fn a_conflict_that_begins_is_told() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let r = with(PASS);
        git(&r, &["add", "."]);
        git(&r, &["commit", "-qm", "base"]);
        git(&r, &["branch", "-M", "ours"]);
        git(&r, &["checkout", "-qb", "side"]);
        for branch in ["side", "ours"] {
            git(&r, &["checkout", "-q", branch]);
            fs::write(r.root.join("a"), branch).unwrap();
            git(&r, &["add", "a"]);
            git(&r, &["commit", "-qm", branch]);
        }
        r.status(&["--wait=20000", FILE], 0);
        let told = wait(&r, (20_000, &[FILE]), at, |r| {
            git(r, &["merge", "side"]);
            let stored = || {
                let sql = "SELECT count(*) FROM meta WHERE key LIKE 'merge-hold:%'";
                let n: i64 = db(r).query_row(sql, [], |row| row.get(0)).unwrap();
                n > 0
            };
            until("no hold", stored);
        });
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["outcome"], "on-hold", "{}", told.why);
    }
}

fn sql(text: &'static str) -> impl Fn(&Repo) + Send + Sync + 'static {
    move |r| {
        let db = db(r);
        db.busy_timeout(Duration::from_secs(5)).unwrap();
        db.execute_batch(text).unwrap();
    }
}

const GONE: &str = "UPDATE test_file_keys SET key=key||'-gone'";

#[test]
fn a_key_that_is_gone_is_no_verdict() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        for test in [PASS, FAIL] {
            let told = wait(&with(test), (2500, &[FILE]), at, sql(GONE));
            assert_eq!(told.code, Some(3), "{}", told.why);
            assert_eq!(told.selection()["result"], "none", "{}", told.why);
        }
    }
}

/// It is away only while the status is read, which so has no failure to show.
#[test]
fn a_key_that_came_back_is_the_same_result() {
    for (test, code, result) in [(PASS, 0, "pass"), (FAIL, 1, "fail")] {
        let r = with(test);
        let (here, due) = (r.clone(), AtomicBool::new(true));
        let relay = Relay::crowded(&r, move |step| {
            match step {
                Step::Before if due.load(Ordering::Acquire) => sql(GONE)(&here),
                Step::Proof if due.swap(false, Ordering::AcqRel) => {
                    sql("UPDATE test_file_keys SET key=replace(key,'-gone','')")(&here);
                }
                _ => (),
            }
            true
        });
        let (child, _) = spawn_via(&r, &relay, &["--wait=20000", FILE]);
        ended(child, &relay).ends(code, result);
    }
}

const RETRY: [&str; 4] = ["retry", FILE, "--reason", "environment"];

/// A test that fails until `../fixed` is there, and then waits for `../release`.
const FLAKY: &str = "import test from 'node:test';import {n} from './m.mjs';
import {appendFileSync,existsSync} from 'node:fs';
test('t',async()=>{appendFileSync('../ran','x');if(!existsSync('../fixed'))throw Error('red with '+n);
while(!existsSync('../release'))await new Promise(r=>setTimeout(r,20));});\n";

#[test]
fn a_failure_whose_next_run_passes_is_no_failure() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let r = with(FLAKY);
        for name in ["fixed", "release"] {
            fs::write(r.home.join(name), "").unwrap();
        }
        let told = wait(&r, (20_000, &[FILE]), at, |r| {
            r.run(&RETRY, 0);
            let sql = "SELECT count(*) FROM results r JOIN checks c ON r.check_id=c.id
                JOIN test_file_keys f ON r.key=f.key
                WHERE c.test_path=? AND c.kind='test' AND r.outcome='pass'";
            until("no pass", || {
                let n: i64 = db(r).query_row(sql, [FILE], |row| row.get(0)).unwrap();
                n > 0
            });
        });
        told.again();
        told.ends(0, "pass");
    }
}

#[test]
fn a_retry_that_runs_is_not_answered_with_the_old_result() {
    for at in [Step::Before, Step::Proof, Step::Asked, Step::Told] {
        let r = with(FLAKY);
        fs::write(r.home.join("fixed"), "").unwrap();
        let told = wait(&r, (4000, &[FILE]), at, |r| {
            r.run(&RETRY, 0);
            until("it does not run", || row(r).1.as_deref() == Some("running"));
        });
        fs::write(r.home.join("release"), "").unwrap();
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["result"], "none", "{}", told.why);
    }
}

/// The daemon has queued it, though the store may not say so yet.
#[test]
fn a_retry_that_was_accepted_is_not_answered_with_the_old_result() {
    for at in [Step::Before, Step::Proof, Step::Asked] {
        let r = with(FLAKY);
        for name in ["fixed", "release"] {
            fs::write(r.home.join(name), "").unwrap();
        }
        let told = wait(&r, (20_000, &[FILE]), at, |r| {
            r.run(&RETRY, 0);
        });
        told.again();
        told.ends(0, "pass");
    }
}

/// The question names the registration that the look began with.
#[test]
fn a_daemon_that_restarts_is_not_asked_as_the_old_one() {
    let r = with(PASS);
    let told = wait(&r, (20_000, &[FILE]), Step::Asked, |r| {
        r.run(&["stop"], 0);
        r.run(&["start"], 0);
    });
    let own = told.own();
    assert!(!own[0].success(), "{}", told.why);
    match told.code {
        Some(0) => told.again(),
        code => assert_eq!(code, Some(3), "{}", told.why),
    }
}

/// The set of the tests would have to be proved too.
#[test]
fn a_folder_and_a_source_wait_as_before() {
    let r = with(PASS);
    // Also where they select no other file than the one that is named too.
    for paths in [&["."][..], &["m.mjs"], &["m.mjs", FILE], &[".", FILE]] {
        let told = wait(&r, (2500, paths), Step::Asked, |_| ());
        assert_eq!(told.code, Some(3), "{}", told.why);
        assert_eq!(told.selection()["result"], "none", "{}", told.why);
        assert_eq!(told.own().len(), 0, "{}", told.why);
    }
}

/// It compares the whole tree, so no look on the way asks for it.
#[test]
fn the_daemon_is_asked_once_when_the_named_result_is_there() {
    let r = ready();
    armed(&r);
    let relay = Relay::crowded(&r, |_| true);
    let (child, _) = spawn_via(&r, &relay, &["--wait=30000", FILE]);
    sleep(Duration::from_millis(4200));
    let released = relay.elapsed();
    release(&r);
    let told = ended(child, &relay);
    told.ends(0, "pass");
    assert!(told.looks() >= 4, "{}", told.why);
    let [own] = told.own()[..] else {
        panic!("{}", told.why)
    };
    assert!(own.at > released, "{}", told.why);
}

/// As with a tree that takes long to compare: the wait goes on without the answer,
/// does not ask again, and ends when nothing else moves, as before.
#[test]
fn a_slow_comparison_does_not_hold_the_answer() {
    let r = with(PASS);
    let calm = Instant::now() + Duration::from_secs(4);
    let relay = Relay::crowded(&r, move |step| {
        if step == Step::Asked {
            sleep(Duration::from_millis(1500));
        }
        Instant::now() < calm
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=20000", FILE]);
    let told = ended(child, &relay);
    told.ends(0, "pass");
    let [own] = told.own()[..] else {
        panic!("{}", told.why)
    };
    let next = told.calls.iter().find(|c| c.at > own.at).unwrap();
    let held = next.at - own.at;
    let (least, most) = (Duration::from_millis(400), Duration::from_millis(1400));
    assert!(held > least && held < most, "{held:?} {}", told.why);
}
