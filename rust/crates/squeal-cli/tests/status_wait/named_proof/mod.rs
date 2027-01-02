//! 032-1395: the result of a named test file counts while others land. In each
//! look here the counts of all files move, as when another result lands. So each
//! answer comes from the question about the named files alone, and each event comes
//! at a fixed step of the look.
mod edits;
mod holds;
mod lists;
mod runs;
mod sets;
mod time;
mod wide;
use super::{
    Repo,
    boundary::spawn_via,
    guard::db,
    pace::{armed, finish, ready, release},
    relay::{CHECKPOINT, Call, Instead, Relay, Step},
};
use squeal_daemon::socket::Refusal;
use squeal_json::{Value, object, to_string};
use std::{
    fs,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering},
    },
    thread::sleep,
    time::{Duration, Instant, SystemTime},
};

const FILE: &str = "x.test.mjs";
const STEPS: [Step; 4] = [Step::Before, Step::Proof, Step::Asked, Step::Told];
const PASS: &str = "import test from 'node:test';import {n} from './m.mjs';
test('t',()=>{if(n!==1)throw Error('n is '+n)});\n";
const FAIL: &str = "import test from 'node:test';import {n} from './m.mjs';
import {appendFileSync} from 'node:fs';
test('t',()=>{appendFileSync('../ran','x');throw Error('red with '+n)});\n";

/// Whether the store has the result of the last run that wrote to `../ran`.
fn saved(r: &Repo) -> bool {
    let wrote = fs::metadata(r.home.join("ran"))
        .unwrap()
        .modified()
        .unwrap();
    let wrote = wrote.duration_since(SystemTime::UNIX_EPOCH).unwrap();
    let sql = "SELECT max(recorded_at) FROM results r JOIN checks c ON r.check_id=c.id
        WHERE c.full_name='t'";
    let at: i64 = db(r).query_row(sql, [], |row| row.get(0)).unwrap();
    at as u128 > wrote.as_millis()
}

/// The file has run with this content, a new failure twice.
fn with(test: &str) -> Arc<Repo> {
    beside(&[], test)
}

/// As `with`, beside these files.
fn beside(files: &[(&str, &str)], test: &str) -> Arc<Repo> {
    // Those fail at first.
    let writes = test.contains("../ran");
    let r = ready();
    for (path, text) in files {
        let path = r.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    fs::write(r.root.join("m.mjs"), "export const n=1;\n").unwrap();
    fs::write(r.root.join(FILE), test).unwrap();
    r.status(&["--wait=20000", FILE], writes.into());
    if writes {
        until("no second run", || {
            fs::read(r.home.join("ran")).unwrap().len() == 2
        });
        until("the second is not saved", || saved(&r));
        // The daemon has taken note of that as well.
        r.status(&["--wait=20000", FILE], 1);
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
        // Each asks for the counts of all files twice. A status alone is no look: it
        // asks whether there is a list.
        let full = |c: &&Call| c.checkpoint == 1;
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

/// `on`: others land also in the looks after that one. Not for ever once the question
/// has had all its time: on a slow machine the daemon once answered nothing for 560 ms,
/// and from then on only a look at the whole ends the wait.
fn wait_and(
    r: &Arc<Repo>,
    (ms, paths): (u64, &[&str]),
    at: Step,
    event: impl Fn(&Repo) + Send + Sync + 'static,
    on: bool,
) -> Told {
    let (here, due) = (r.clone(), AtomicBool::new(true));
    let calm = AtomicBool::new(false);
    let (began, spent) = (Mutex::new(None::<Instant>), AtomicU64::new(0));
    let first = Arc::new(AtomicUsize::new(0));
    let (looks, at_look) = (AtomicUsize::new(0), first.clone());
    let relay = Relay::crowded(r, move |step| {
        let mut question = began.lock().unwrap();
        if let Some(began) = question.take() {
            let ms = began.elapsed().as_millis() as u64;
            if spent.fetch_add(ms, Ordering::AcqRel) + ms >= 400 {
                calm.store(true, Ordering::Release);
            }
        }
        if step == Step::Asked {
            *question = Some(Instant::now());
        }
        drop(question);
        if step == Step::Before {
            looks.fetch_add(1, Ordering::AcqRel);
        }
        if step == Step::Before && !on && !due.load(Ordering::Acquire) {
            calm.store(true, Ordering::Release);
        }
        if step == at && due.swap(false, Ordering::AcqRel) {
            at_look.store(looks.load(Ordering::Acquire), Ordering::Release);
            event(&here);
        }
        !calm.load(Ordering::Acquire)
    });
    let wait = format!("--wait={ms}");
    let (child, _) = spawn_via(r, &relay, &[&[&wait[..]], paths].concat());
    let mut told = ended(child, &relay);
    told.why = format!("{at:?} {}", told.why);
    let first = first.load(Ordering::Acquire);
    // Without a last question, nothing comes before or after it.
    let none = first == 0 && at != Step::Proof && told.own().is_empty();
    assert!(first == 1 || none, "event in look {first}: {}", told.why);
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

/// The revision of this file's row, and what it waits for.
fn row(r: &Repo, file: &str) -> (i64, Option<String>) {
    let sql = "SELECT revision,pending FROM test_file_keys WHERE path=?";
    let read = |row: &rusqlite::Row<'_>| Ok((row.get(0)?, row.get(1)?));
    db(r).query_row(sql, [file], read).unwrap()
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
