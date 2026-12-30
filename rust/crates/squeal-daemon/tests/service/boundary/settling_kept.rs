//! 032-1211: an edit leaves the results of the other tests as they were, also
//! when the tests run on a machine. Only its listing can say that the machine
//! still is what they were made on. Until then nobody tells one as a fix.
use super::super::told::stop;
use super::*;

const A: &str = "a.test.mjs";
const B: &str = "b.test.mjs";

fn count(f: &Fixture, sql: &'static str) -> i64 {
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        tx.query_row(sql, [], |r| r.get(0))
    })
    .unwrap()
}

const KEYS: &str = "SELECT count(key) FROM test_file_keys";

/// The fix of `b` is saved and untold. Then `a` is edited, and the machine is
/// asked for its list and does not answer. `moved`: it changed before that, and
/// `b` fails on it.
fn edited(moved: bool, at_stop: bool) -> (Fixture, Tree) {
    let mut peer = peer_config().as_object().unwrap().clone();
    for flag in ["packages", "made"] {
        peer.insert(flag, true);
    }
    let (f, t) = start(peer.into());
    if at_stop {
        let config = t.root.join("squeal.config.json");
        let text = fs::read_to_string(&config).unwrap();
        fs::write(config, text.replace(r#""at":"edit""#, r#""at":"stop""#)).unwrap();
    }
    t.request(&f, B);
    t.settled(&f, B, "pass");
    t.silent(&f);
    t.edit(&f, B, "broken", "fail");
    told(t.batch(&f), FAILED, B);
    t.edit(&f, B, "repaired", "pass");
    if moved {
        fs::write(t.home.join("resolved"), r#"{"alias":"moved"}"#).unwrap();
        fs::write(t.home.join("fails"), B).unwrap();
    }
    t.hold("testFiles");
    let held = t.held("testFiles");
    let revision = || t.status(&f)["observation"]["revision"].as_i64();
    let before = revision();
    fs::write(t.root.join(A), format!("{PASS}// next")).unwrap();
    wait(|| revision() > before && t.held("testFiles") > held);
    // Else the withdrawal is of everything, and there is nothing to tell.
    eprintln!("PROBE keys {}", count(&f, KEYS));
    (f, t)
}

#[track_caller]
fn no_fix(f: &Fixture, t: &Tree) {
    for _ in 0..2 {
        if let Ok(Some(text)) = t.batch(f) {
            assert!(!text.contains(FIXED), "{text}");
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_from_before_the_machine_moved_is_not_told() {
    let (f, t) = edited(true, false);
    no_fix(&f, &t);
    t.release("testFiles");
    t.request(&f, B);
    t.settled(&f, B, "fail");
    no_fix(&f, &t);
}

/// The mark is in the store, so the next daemon has it too.
#[test]
#[ignore = "requires paired Node executables"]
fn nor_is_it_after_a_restart() {
    let (f, mut t) = edited(true, false);
    f.service.unregister(&t.root, &t.id, end()).unwrap();
    t.id = f.register();
    no_fix(&f, &t);
    t.release("testFiles");
    t.request(&f, B);
    t.settled(&f, B, "fail");
    no_fix(&f, &t);
}

/// Then nothing is known of any test, as for an edit that withdraws them all.
#[test]
#[ignore = "requires paired Node executables"]
fn nor_is_it_when_the_machine_is_lost() {
    let (f, t) = edited(false, false);
    fs::write(t.home.join("ssh"), "#!/bin/sh\nexit 255\n").unwrap();
    let calls = fs::read_to_string(t.home.join("calls")).unwrap();
    let mut lists = calls.lines().rev();
    let lane = lists.find_map(|l| l.strip_suffix(" there testFiles"));
    let mut kill = std::process::Command::new("/bin/kill");
    assert!(
        kill.args(["-KILL", lane.unwrap()])
            .status()
            .unwrap()
            .success()
    );
    no_fix(&f, &t);
    wait(|| count(&f, KEYS) == 0);
    no_fix(&f, &t);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_fix_is_told_once_the_machine_has_listed() {
    let (f, t) = edited(false, false);
    no_fix(&f, &t);
    t.release("testFiles");
    t.settled(&f, A, "pass");
    told(t.batch(&f), FIXED, B);
    t.silent(&f);
}

/// A Stop does not end on the kept results.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_waits_for_the_list() {
    let (f, t) = edited(true, true);
    let at_end = Event::Stop {
        active: false,
        guarded: false,
    };
    let mut hook = event(Harness::ClaudeCode, "main", None, at_end);
    hook.session = t.session.as_str().into();
    let reply = t.hook(&f, &hook);
    match &reply {
        Ok(Reply::Pending { retry_ms, .. }) => eprintln!("PROBE stop pending {retry_ms}"),
        Ok(Reply::Answer { answer, report, .. }) => {
            let (kind, text) = match answer {
                Answer::Silent => ("silent", None),
                Answer::Context(t) => ("context", t.as_str()),
                Answer::Block(t) => ("block", t.as_str()),
                Answer::Continue(t) => ("continue", t.as_str()),
                _ => ("other", None),
            };
            eprintln!("PROBE stop {kind} report={} {text:?}", report.is_some());
        }
        Ok(_) => eprintln!("PROBE stop another reply"),
        Err(e) => eprintln!("PROBE stop refused {e:?}"),
    }
    t.release("testFiles");
    t.settled(&f, B, "fail");
    let text = stop(&f, &t).expect("the failure on the machine as it is");
    assert!(text.contains(B) && !text.contains(FIXED), "{text}");
}
