//! 032-1405. Tests that run move keys, and the daemon cannot say for a moment
//! which tests read a source. A wait that names one goes on meanwhile.
use super::super::relay::{CHECKPOINT, Instead};
use super::*;
use squeal_daemon::socket::Refusal;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::{sync::Arc, time::Instant};

#[test]
#[ignore = "requires pnpm install"]
fn a_source_wait_outlasts_refused_questions_while_its_tests_run() {
    let r = Repo::new();
    readers(&r, 1, 0);
    let slow = "import {it} from 'vitest';import {x} from './lib.mjs';it('x',async()=>{await new Promise(r=>setTimeout(r,9000));if(x!==1)throw Error('x')},20000);\n";
    fs::write(r.root.join("lib.test.mjs"), slow).unwrap();
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let refused = Arc::new(AtomicUsize::new(0));
    let (count, began) = (refused.clone(), Instant::now());
    let relay = Relay::replying(&r, move |c, _| {
        let readers = c.tag == CHECKPOINT && !c.plain_checkpoint();
        (readers && began.elapsed() < Duration::from_secs(7)).then(|| {
            count.fetch_add(1, Ordering::Relaxed);
            Instead::Refuse(Refusal::Busy)
        })
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "lib.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}", relay.timeline());
    assert!(refused.load(Ordering::Relaxed) > 1, "{why}");
    assert_eq!(code, Some(0), "{why}\n{v}");
    assert_all_current(&v, 2);
}

// The wait has its answer and stays open only for the linter, which lags. No
// test runs. One refusal at its begin and one later are not one long refusal.
#[test]
#[ignore = "requires pnpm install"]
fn an_answer_between_two_refusals_begins_the_count_anew() {
    let r = Repo::new();
    let modules = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../node_modules");
    std::os::unix::fs::symlink(modules.join("eslint"), r.root.join("node_modules/eslint")).unwrap();
    let rules = "export default [{rules:{'no-debugger':'error'}}];";
    fs::write(r.root.join("eslint.config.mjs"), rules).unwrap();
    let config = r#"{"coverage":{"enabled":false},"lint":{"enabled":true,"tools":["eslint"],"include":["lib.mjs"]}}"#;
    readers_with(&r, 1, 0, config);
    r.status(&["--wait=30000", "lib.mjs"], 0);
    // The linter stores how far it is a little after that answer.
    let lag =
        "UPDATE meta SET value=json_set(value,'$.revision',-1) WHERE key LIKE 'lint-cursor:%'";
    let (store, end) = (
        r.root.join(".git/squeal/lint.sqlite"),
        Instant::now() + Duration::from_secs(20),
    );
    let lagging = || {
        let there = rusqlite::OpenFlags::SQLITE_OPEN_READ_WRITE;
        rusqlite::Connection::open_with_flags(&store, there)?.execute(lag, [])
    };
    loop {
        match lagging() {
            Ok(1..) => break,
            not_yet => assert!(Instant::now() < end, "{not_yet:?}"),
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let refused = Arc::new(AtomicUsize::new(0));
    let (count, began) = (refused.clone(), Instant::now());
    let relay = Relay::replying(&r, move |c, _| {
        let readers = c.tag == CHECKPOINT && !c.plain_checkpoint();
        let due = match count.load(Ordering::Relaxed) {
            0 => true,
            1 => began.elapsed() > Duration::from_secs(6),
            _ => false,
        };
        (readers && due).then(|| {
            count.fetch_add(1, Ordering::Relaxed);
            Instead::Refuse(Refusal::Busy)
        })
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=9000", "lib.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}", relay.timeline());
    assert_eq!(refused.load(Ordering::Relaxed), 2, "{why}");
    assert_eq!(code, Some(0), "{why}\n{v}");
    assert_all_current(&v, 2);
}

// While tests run, the daemon saves now and then, and for that moment it refuses
// each question. The wait that looks just then knows no readers: it asks again
// with its next look, not when the tests it still waits for have ended.
#[test]
#[ignore = "requires pnpm install"]
fn a_question_refused_during_a_run_is_asked_again_at_the_next_look() {
    let r = Repo::new();
    readers(&r, 1, 0);
    let slow = "import {it} from 'vitest';import {x} from './lib.mjs';it('x',async()=>{await new Promise(r=>setTimeout(r,8000));if(x!==1)throw Error('x')},20000);\n";
    fs::write(r.root.join("lib.test.mjs"), slow).unwrap();
    fs::write(r.root.join("lib.mjs"), "export const x = 1; // edited\n").unwrap();
    let saves = AtomicUsize::new(0);
    let relay = Relay::replying(&r, move |c, before| {
        let held = c.body.contains("[\"holding\",");
        let readers = c.tag == CHECKPOINT && !c.plain_checkpoint();
        let due = match saves.load(Ordering::Relaxed) {
            0 => {
                held && before
                    .iter()
                    .filter(|c| c.body.contains("[\"holding\","))
                    .count()
                    == 5
            }
            1 => readers,
            _ => false,
        };
        due.then(|| {
            saves.fetch_add(1, Ordering::Relaxed);
            Instead::Refuse(Refusal::Busy)
        })
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=60000", "lib.mjs"]);
    let (code, v, stderr) = finish(child);
    relay.drain();
    let why = format!("calls:{}\n{stderr}", relay.timeline());
    assert_eq!(code, Some(0), "{why}\n{v}");
    assert_all_current(&v, 2);
    let calls = relay.calls();
    let asked: Vec<_> = calls
        .iter()
        .filter(|c| c.tag == CHECKPOINT && !c.plain_checkpoint())
        .collect();
    let refused = asked.iter().position(|c| !c.success()).expect(&why);
    let gap = asked[refused + 1].at - asked[refused].at;
    assert!(gap < Duration::from_millis(2500), "{gap:?} {why}");
    // It knows them again, and pauses as before: no look a second to the end.
    let looks = calls.iter().filter(|c| c.tag == STATUS).count();
    assert!(looks <= 6, "{looks} looks {why}");
}
