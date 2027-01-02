//! 032-635: a wait's question to run queued files sooner, a source path's
//! readers or files named themselves, when the daemon does not take it at the
//! first look. Files past the edit tier then stay in catch-up's quiet wait,
//! longer than any of these waits.
use super::{
    Repo,
    boundary::spawn_via,
    pace::finish,
    readers::readers_with,
    relay::{Instead, REFRESH, Relay, STATUS, Sooner},
};
use squeal_daemon::socket::Refusal;
use squeal_json::Value;
use std::{
    fs,
    time::{Duration, Instant},
};

const READERS: usize = 8;

/// An edit whose own test has run: most of its readers are in catch-up.
fn edited() -> Repo {
    let r = Repo::new();
    let config = r#"{"runner":{"tierSize":2},"coverage":{"enabled":false}}"#;
    readers_with(&r, READERS, 0, config);
    edit(&r, "edited");
    let own = r.status(&["--wait=60000", "lib.test.mjs"], 0);
    assert_eq!(own["selection"]["result"], "pass", "{own}");
    // The wait ends with its own file's result, while the edit's other run
    // starts. A daemon in that moment is busy by itself, or its first answer
    // proves nothing, and either is one question more than a test expects.
    let end = Instant::now() + Duration::from_secs(30);
    let mut before = Value::Null;
    loop {
        let pending = r.status(&[], 0)["pendingTestFiles"].clone();
        let idle = pending["running"]["files"]
            .as_array()
            .is_some_and(|f| f.is_empty());
        if idle && pending == before {
            return r;
        }
        assert!(Instant::now() < end, "{pending}");
        before = pending;
        std::thread::sleep(Duration::from_millis(300));
    }
}

fn edit(r: &Repo, what: &str) {
    let text = format!("export const x = 1; // {what}\n");
    fs::write(r.root.join("lib.mjs"), text).unwrap();
}

struct End {
    code: Option<i32>,
    v: Value,
    stderr: String,
    why: String,
}

fn wait(r: &Repo, relay: &Relay, ms: u64, paths: &[&str]) -> End {
    let time = format!("--wait={ms}");
    let (child, _) = spawn_via(r, relay, &[&[&time[..]], paths].concat());
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}\n{v}", relay.timeline());
    relay.assert_exercised(&why);
    End {
        code,
        v,
        stderr,
        why,
    }
}

impl End {
    fn passed(&self, files: usize) {
        let sel = &self.v["selection"];
        assert_eq!(self.code, Some(0), "{}", self.why);
        assert_eq!(sel["outcome"], "settled", "{}", self.why);
        let current = sel["verdict"]["byClass"]["current"].as_i64();
        assert_eq!(current, Some(files as i64), "{}", self.why);
        self.named(0);
    }
    fn timed_out(&self) {
        assert_eq!(self.code, Some(3), "{}", self.why);
        assert_eq!(self.v["selection"]["outcome"], "timeout", "{}", self.why);
    }
    /// Lines about a question, whatever the number of looks.
    fn named(&self, lines: usize) {
        let told = self.stderr.matches("not moved up").count();
        assert_eq!(told, lines, "{}", self.why);
    }
}

fn looks(relay: &Relay) -> usize {
    let calls = relay.calls();
    let looks = calls.iter().filter(|c| matches!(c.tag, STATUS | REFRESH));
    looks.count()
}

/// The files to wait for with the one kind of question: all the readers of
/// `lib.mjs`, or one that is still queued, named itself.
fn paths(r: &Repo, own: bool) -> (Vec<String>, usize) {
    if own {
        return (vec![queued(r)], 1);
    }
    (vec!["lib.mjs".into()], READERS + 1)
}

fn queued(r: &Repo) -> String {
    let v = r.status(&[], 0);
    let files = &v["pendingTestFiles"]["queued"]["files"];
    let last = files.as_array().and_then(|f| f.last());
    last.expect("a queued file")["path"]
        .as_str()
        .unwrap()
        .into()
}

const BUSY: Option<Instead> = Some(Instead::Refuse(Refusal::Busy));
const KINDS: [bool; 2] = [false, true];

/// Each kind of question on its own worktree, side by side.
fn each(test: impl Fn(&Repo, &[&str], usize) + Sync) {
    std::thread::scope(|s| {
        for own in KINDS {
            let test = &test;
            s.spawn(move || {
                let r = edited();
                let (paths, files) = paths(&r, own);
                let paths: Vec<_> = paths.iter().map(String::as_str).collect();
                test(&r, &paths, files);
            });
        }
    });
}

/// Not a loop beside a busy engine: a look's pause is between two questions.
fn apart(asked: &[(Sooner, Duration)], why: &str) {
    for two in asked.windows(2) {
        assert!(two[1].1 - two[0].1 > Duration::from_millis(500), "{why}");
    }
}

// Benchmark size-l, 2026-12-25: the daemon was busy for this one moment, and
// 17 readers of an edit stayed queued for the whole minute of the wait.
#[test]
#[ignore = "requires pnpm install"]
fn a_busy_daemon_is_asked_again_at_the_next_look() {
    each(|r, paths, files| {
        let relay = Relay::answering(r, |_, n| if n == 0 { BUSY } else { None });
        let end = wait(r, &relay, 30_000, paths);
        end.passed(files);
        let asked = relay.asked();
        assert_eq!(asked.len(), 2, "{}", end.why);
        assert_eq!(asked[0].0, asked[1].0, "{}", end.why);
        apart(&asked, &end.why);
    });
}

#[test]
#[ignore = "requires pnpm install"]
fn a_daemon_busy_to_the_end_is_asked_once_a_look_and_named_once() {
    each(|r, paths, _| {
        let relay = Relay::answering(r, |_, _| BUSY);
        let end = wait(r, &relay, 4000, paths);
        end.timed_out();
        end.named(1);
        let asked = relay.asked().len();
        assert!((2..=looks(&relay)).contains(&asked), "{}", end.why);
    });
}

// Taken is taken: the same edit's files are not asked for again, although
// they still wait. Nor is anything said: the wait lost no question.
#[test]
#[ignore = "requires pnpm install"]
fn a_question_the_daemon_took_is_not_repeated_for_the_same_edit() {
    each(|r, paths, _| {
        let relay = Relay::answering(r, |_, _| Some(Instead::Take));
        let end = wait(r, &relay, 4000, paths);
        end.timed_out();
        end.named(0);
        assert_eq!(relay.asked().len(), 1, "{}", end.why);
        assert!(looks(&relay) > 2, "{}", end.why);
    });
}

#[test]
#[ignore = "requires pnpm install"]
fn a_refusal_for_good_is_named_and_not_repeated() {
    each(|r, paths, _| {
        let gone = Instead::Refuse(Refusal::NotRegistered);
        let relay = Relay::answering(r, move |_, _| Some(gone));
        let end = wait(r, &relay, 4000, paths);
        end.timed_out();
        end.named(1);
        assert_eq!(relay.asked().len(), 1, "{}", end.why);
    });
}

/// 032-1377: its look already said that somebody waits for it.
#[test]
#[ignore = "requires pnpm install"]
fn a_named_file_runs_though_the_daemon_is_busy_for_its_question() {
    let r = edited();
    let file = queued(&r);
    let relay = Relay::sooner(&r, |_, _| BUSY);
    wait(&r, &relay, 30_000, &[&file]).passed(1);
}

// Two questions, each with its own answer: the one taken is not asked again
// for the other's sake.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_with_both_questions_repeats_only_the_one_refused() {
    std::thread::scope(|s| {
        for own in KINDS {
            s.spawn(move || {
                let r = edited();
                let relay = Relay::answering(&r, move |what, n| {
                    let refused = n == 0 && (what == Sooner::Own) == own;
                    if refused { BUSY } else { None }
                });
                let file = queued(&r);
                let end = wait(&r, &relay, 30_000, &["lib.mjs", &file]);
                end.passed(READERS + 1);
                let count = |own: bool| {
                    let asked = relay.asked();
                    asked.iter().filter(|a| (a.0 == Sooner::Own) == own).count()
                };
                assert_eq!((count(own), count(!own)), (2, 1), "{}", end.why);
            });
        }
    });
}

// 019 D6: a named wait never asks to open the manual group.
#[test]
#[ignore = "requires pnpm install"]
fn a_wait_for_a_manual_file_asks_no_question() {
    let r = Repo::new();
    let config = r#"{"coverage":{"enabled":false},"nodeTest":[{"name":"app","include":["*.node.mjs"]}],"checks":[{"name":"suite","runner":"nodeTest","at":"manual"}]}"#;
    let body = "import test from 'node:test';import {x} from './lib.mjs';test('m',()=>{if(x!==1)throw Error('x')});\n";
    fs::write(r.root.join("m.node.mjs"), body).unwrap();
    readers_with(&r, 0, 0, config);
    edit(&r, "edited");
    r.status(&["--wait=60000", "lib.test.mjs"], 0);
    let relay = Relay::answering(&r, |_, n| if n < 2 { BUSY } else { None });
    let end = wait(&r, &relay, 30_000, &["m.node.mjs"]);
    assert!(relay.asked().is_empty(), "{}", end.why);
    assert_eq!(end.code, Some(3));
    assert_eq!(end.v["wait"]["outcome"], "slow");
    assert_eq!(end.v["wait"]["leftForPause"][0]["path"], "m.node.mjs");
    assert!(
        end.stderr.contains("run suite m.node.mjs --wait 60000"),
        "{}",
        end.why
    );
}

// A new edit takes the readers to new inputs and back into the queue. The
// wait asks for those, as its verdict is about them.
#[test]
#[ignore = "requires pnpm install"]
fn a_new_edit_during_the_wait_has_its_own_readers_moved_up() {
    let r = edited();
    let lib = r.root.join("lib.mjs");
    let relay = Relay::answering(&r, move |_, n| {
        if n > 0 {
            return None;
        }
        // Between the look and its question.
        fs::write(&lib, "export const x = 1; // edited again\n").unwrap();
        Some(Instead::Take)
    });
    let end = wait(&r, &relay, 30_000, &["lib.mjs"]);
    end.passed(READERS + 1);
    let asked = relay.asked();
    let (first, last) = (asked[0].0, asked.last().unwrap().0);
    let (Sooner::Readers(first), Sooner::Readers(last)) = (first, last) else {
        panic!("{}", end.why)
    };
    assert!(first < last, "{}", end.why);
}

// Its question names no revision: the daemon keeps the file's place.
#[test]
#[ignore = "requires pnpm install"]
fn a_new_edit_after_the_own_question_does_not_lose_it() {
    let r = edited();
    let (lib, file) = (r.root.join("lib.mjs"), queued(&r));
    let relay = Relay::answering(&r, move |_, n| {
        if n == 0 {
            fs::write(&lib, "export const x = 1; // edited again\n").unwrap();
        }
        None
    });
    let end = wait(&r, &relay, 30_000, &[&file]);
    end.passed(1);
}
