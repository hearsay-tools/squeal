//! The runner host that stays in the container (032-888).
use super::kept::{calls, count, forget, js, js_with, relist};
use super::*;

const PASS: &str = "export default 1;";
const FAIL: &str = "export default 2;";

fn host(t: &Scratch) -> String {
    let pid = fs::read_to_string(t.0.join("host-pid")).unwrap();
    pid.trim().to_owned()
}
fn signal(pid: &str, name: &str) -> bool {
    let sent = Command::new("/bin/kill")
        .args([name, pid])
        .output()
        .unwrap();
    sent.status.success()
}
fn gone(pid: &str) {
    until(|| !signal(pid, "-0"));
}
/// The outcome after an edit of the module.
fn edit(t: &Scratch, e: &mut WorktreeEngine, now: u64, text: &str) -> ResultBatch {
    t.write("n.mjs", text);
    e.reconcile();
    let ran = result(e, now);
    let wanted = if text == PASS {
        Outcome::Pass
    } else {
        Outcome::Fail
    };
    assert_eq!(ran.files[0].decision, Decision::Accepted, "{ran:?}");
    assert_eq!(ran.files[0].states[0].outcome, wanted, "{ran:?}");
    ran
}
fn ready(e: &mut WorktreeEngine, now: u64) {
    until(|| {
        assert!(pump(e, now).is_none());
        e.control().ready
    });
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn one_host_answers_every_edit_with_the_key_of_a_fresh_one() {
    let t = Scratch::new("warm");
    let mut e = js(&t);
    let first = result(&mut e, 0);
    ready(&mut e, 0);
    assert_eq!(count(&t, "hosted"), 1, "{:?}", calls(&t));
    let was = host(&t);
    forget(&t);
    let fail = edit(&t, &mut e, 1, FAIL);
    let pass = edit(&t, &mut e, 2, PASS);
    ready(&mut e, 2);
    assert_eq!(pass.files[0].key, first.files[0].key);
    // Another file, and one less: the list is of this moment.
    t.write(
        "b.test.mjs",
        "import test from 'node:test';test('b',()=>{});",
    );
    e.reconcile();
    assert_eq!(result(&mut e, 3).files[0].file.path, "b.test.mjs");
    fs::remove_file(t.0.join("repo/b.test.mjs")).unwrap();
    e.reconcile();
    ready(&mut e, 4);
    assert_eq!(e.status().files.len(), 1);
    let seen = calls(&t);
    // Looks, and no process of ours: the open shell tells the rest.
    assert!(seen.iter().all(|c| c == "inspect"), "{seen:?}");
    // One for the listing and one before the result counts, for four edits.
    assert!(seen.len() <= 12, "{seen:?}");
    e.shutdown().unwrap();
    gone(&was);

    // Without the open host the keys are the same.
    let t = Scratch::new("warm-fresh");
    fs::write(t.0.join("no-host"), "").unwrap();
    let mut e = js(&t);
    assert_eq!(result(&mut e, 0).files[0].key, first.files[0].key);
    assert_eq!(edit(&t, &mut e, 1, FAIL).files[0].key, fail.files[0].key);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_host_that_died_is_replaced() {
    let t = Scratch::new("warm-died");
    let mut e = js(&t);
    result(&mut e, 0);
    ready(&mut e, 0);
    let first = host(&t);
    assert!(signal(&first, "-KILL"));
    gone(&first);
    forget(&t);
    edit(&t, &mut e, 1, FAIL);
    assert_eq!(count(&t, "hosted"), 1, "{:?}", calls(&t));
    e.shutdown().unwrap();
}

/// It has the time that a host outside a container has.
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_host_that_hangs_is_given_up_with_its_container() {
    let t = Scratch::new("warm-hung");
    let mut e = js_with(&t, |reg| reg.call_timeout = Duration::from_secs(3));
    result(&mut e, 0);
    ready(&mut e, 0);
    let first = host(&t);
    assert!(signal(&first, "-STOP"));
    forget(&t);
    t.write("n.mjs", FAIL);
    e.reconcile();
    let mut now = 1;
    until_in(30, || {
        now += 1_000;
        pump(&mut e, now).is_some_and(|ran| {
            ran.files[0].decision == Decision::Accepted
                && ran.files[0].states[0].outcome == Outcome::Fail
        })
    });
    assert!(count(&t, "rm") > 0, "{:?}", calls(&t));
    e.shutdown().unwrap();
    signal(&first, "-KILL");
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_run_that_ends_its_host_runs_again_in_a_host_of_its_own() {
    let t = Scratch::new("warm-ended");
    let mut e = js(&t);
    result(&mut e, 0);
    ready(&mut e, 0);
    let once = t.0.join("once");
    fs::write(&once, "").unwrap();
    forget(&t);
    let pid = host(&t);
    let end = format!("try{{fs.unlinkSync({once:?});process.kill({pid},'SIGKILL')}}catch{{}}");
    t.write("n.mjs", &format!("import fs from 'node:fs';{end}\n{PASS}"));
    e.reconcile();
    let ran = result(&mut e, 1);
    assert_eq!(ran.files[0].decision, Decision::Accepted, "{ran:?}");
    assert_eq!(ran.files[0].states[0].outcome, Outcome::Pass, "{ran:?}");
    assert!(!once.exists());
    assert!(count(&t, "payload") > 0, "{:?}", calls(&t));
    // Nothing of the lost run is left in there.
    assert_eq!(count(&t, "rm"), 1, "{:?}", calls(&t));
    forget(&t);
    edit(&t, &mut e, 2, FAIL);
    assert_eq!(count(&t, "payload"), 0, "{:?}", calls(&t));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn after_three_losses_in_a_row_each_question_has_its_own_host() {
    let t = Scratch::new("warm-lost");
    fs::write(t.0.join("no-host"), "").unwrap();
    let mut e = js(&t);
    result(&mut e, 0);
    for now in 1..5 {
        edit(&t, &mut e, now, if now % 2 == 1 { FAIL } else { PASS });
    }
    relist(&mut e, 5);
    assert_eq!(count(&t, "hosted"), 3, "{:?}", calls(&t));
    let said = e.take_remarks();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].contains("app in container backend"), "{said:?}");
    e.shutdown().unwrap();
}

/// The image gets its new content while the run is under way.
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn an_image_that_moves_during_a_run_leaves_no_result() {
    let t = Scratch::new("warm-image");
    let mut e = js(&t);
    let old = result(&mut e, 0);
    ready(&mut e, 0);
    let was = host(&t);
    let rebuilt = t.0.join("rebuilt");
    t.write(
        "n.mjs",
        &format!("import fs from 'node:fs';fs.writeFileSync({rebuilt:?},'');{PASS}"),
    );
    e.reconcile();
    let mut ran = result(&mut e, 1);
    let refused = &ran.files[0];
    assert_ne!(refused.decision, Decision::Accepted, "{ran:?}");
    let before = refused.key.clone();
    while ran.files[0].decision != Decision::Accepted {
        ran = result(&mut e, 2);
    }
    assert_ne!(ran.files[0].key, before);
    assert_ne!(ran.files[0].key, old.files[0].key);
    gone(&was);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn withdrawn_consent_and_a_new_install_end_the_host() {
    let t = Scratch::new("warm-consent");
    let mut e = js(&t);
    result(&mut e, 0);
    ready(&mut e, 0);
    let first = host(&t);
    let modules = t.0.join("repo/node_modules");
    fs::create_dir_all(&modules).unwrap();
    let lock = r#"{"packages":{"node_modules/x":{"version":"1.0.0"}}}"#;
    fs::write(modules.join(".package-lock.json"), lock).unwrap();
    edit(&t, &mut e, 1, FAIL);
    gone(&first);
    let second = host(&t);
    allow(&t, false);
    e.reconcile();
    until(|| {
        pump(&mut e, 2);
        e.control().problem.is_some()
    });
    gone(&second);
    e.shutdown().unwrap();
}

/// `docker exec` can put another Node in a container that runs. The host still
/// is the old one.
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn another_node_ends_the_host() {
    let t = Scratch::new("warm-node");
    let mut e = js(&t);
    result(&mut e, 0);
    ready(&mut e, 0);
    let was = host(&t);
    fs::write(t.0.join("node-file"), "another\n").unwrap();
    edit(&t, &mut e, 1, FAIL);
    gone(&was);
    ready(&mut e, 1);
    // A file that nobody can tell, as a script in the place of Node.
    fs::write(t.0.join("node-file"), "\n").unwrap();
    let was = host(&t);
    edit(&t, &mut e, 2, PASS);
    gone(&was);
    e.shutdown().unwrap();
}

/// A cut run costs neither the host nor its container.
#[test]
#[ignore = "requires SQUEAL_NODE inside the fake container only"]
fn a_cancelled_run_leaves_the_host() {
    let t = Scratch::new("warm-cut");
    let mut e = js(&t);
    result(&mut e, 0);
    ready(&mut e, 0);
    let was = host(&t);
    let started = t.0.join("started");
    t.write(
        "n.mjs",
        &format!(
            "import fs from 'node:fs';fs.writeFileSync({started:?},'');await new Promise(d=>setTimeout(d,60_000));{PASS}"
        ),
    );
    e.reconcile();
    until(|| {
        assert!(pump(&mut e, 1).is_none());
        started.exists()
    });
    forget(&t);
    t.write("n.mjs", FAIL);
    e.reconcile();
    let mut now = 2;
    until(|| {
        now += 1;
        pump(&mut e, now).is_some_and(|ran| {
            ran.files[0].decision == Decision::Accepted
                && ran.files[0].states[0].outcome == Outcome::Fail
        })
    });
    assert_eq!(host(&t), was);
    assert_eq!(count(&t, "hosted") + count(&t, "rm"), 0, "{:?}", calls(&t));
    e.shutdown().unwrap();
}
