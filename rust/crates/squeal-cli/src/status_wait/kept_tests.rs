use super::decision_tests::{LIMIT, at, current};
use super::*;
use squeal_store::repos::TestFileRef;

/// One file with a current result, `fail` or not, and one that waits.
fn mixed(fail: bool) -> Answer {
    let mut a = current(fail);
    let mut other = current(false).selected.files.remove(0);
    other.row.test_file = TestFileRef::new("", "y.test.mjs");
    other.state = Validity::Pending;
    other.verdict = None;
    a.selected.files.push(other);
    insert(&mut a.status, "daemon", object! {"state"=>"alive"});
    a
}

fn proof(failed: i64) -> Value {
    object! {"revision"=>1i64,"failed"=>failed}
}

fn kept(fail: bool) -> Kept {
    let a = mixed(fail);
    let at = a.start + Duration::from_millis(1_840);
    let proof = proof(i64::from(fail));
    Kept::of(a.status, a.selected, Some(&proof), a.start, at).unwrap()
}

/// What a later look says of the kept cut, after `change`.
fn after(change: impl FnOnce(&mut Answer, &mut Value)) -> bool {
    looked(change, false)
}

/// The same, where the look can have heard the whole queue.
fn looked(change: impl FnOnce(&mut Answer, &mut Value), queue: bool) -> bool {
    let (mut a, mut cut) = (mixed(false), proof(0));
    change(&mut a, &mut cut);
    kept(false).stands(&a.status, &a.selected, &[None, Some(&cut)], queue)
}

#[test]
fn it_answers_as_an_ordinary_incomplete_wait_and_says_when() {
    let (sel, text) = at(kept(false).answer(vec![]), LIMIT);
    assert_eq!(sel["outcome"], "timeout", "{sel}");
    assert_eq!(sel["code"], 3);
    assert_eq!(sel["result"], "none");
    assert_eq!(sel["reason"], "pending");
    assert!(yes(&sel["complete"]));
    assert_eq!(sel["waitedMs"], 2500);
    assert_eq!(sel["testFiles"][1]["path"], "y.test.mjs");
    assert_eq!(sel["testFiles"][1]["state"], "pending");
    let line = "the deadline passed after 2.5 s: 1 test file still pending at revision 1; results are as of 1.8 s, the last look that finished";
    assert!(text.contains(line), "{text}");
    // It shows a failure that it had.
    let (sel, text) = at(kept(true).answer(vec![]), LIMIT);
    assert_eq!(sel["code"], 3);
    assert!(text.contains("known failures 1"), "{text}");
}

#[test]
fn a_verdict_is_never_kept() {
    for fail in [false, true] {
        let a = current(fail);
        assert!(Kept::of(a.status, a.selected, Some(&proof(0)), a.start, a.start).is_none());
    }
    // Nor a cut whose readers nobody knows.
    let mut a = mixed(false);
    a.selected.readers_pending = true;
    assert!(Kept::of(a.status, a.selected, Some(&proof(0)), a.start, a.start).is_none());
}

#[test]
fn a_look_that_knows_nothing_more_leaves_it() {
    assert!(after(|_, _| ()));
    // No answer at all, or a result that landed.
    let a = mixed(false);
    assert!(kept(false).stands(
        &a.status,
        &a.selected,
        &[Some(&Value::Null), None, None],
        false
    ));
    assert!(after(|a, _| {
        a.selected.files[1].state = Validity::Current;
        a.selected.files[1].verdict = Some("pass");
    }));
    // A look that did not hear of all readers.
    assert!(after(|a, _| {
        a.selected.readers_pending = true;
        a.selected.files.clear();
    }));
    let a = mixed(true);
    assert!(kept(true).stands(&a.status, &a.selected, &[Some(&proof(1))], true));
}

#[test]
fn a_failure_that_it_does_not_have_drops_it() {
    // In the store, also of a file that this wait did not name.
    assert!(!after(|a, _| {
        insert(
            &mut a.status,
            "knownFailures",
            current(true).status["knownFailures"].clone(),
        );
    }));
    // Told by the daemon after the store was read.
    assert!(!after(|_, cut| *cut = proof(1)));
}

#[test]
fn an_edit_a_hold_a_withdrawal_or_no_daemon_drops_it() {
    assert!(!after(|a, _| insert(&mut a.status, "revision", 2i64)));
    assert!(!after(|_, cut| insert(cut, "revision", 2i64)));
    assert!(!after(|a, _| insert(
        &mut a.status,
        "holds",
        vec![object! {"cause"=>"merge"}]
    )));
    for flag in ["quiet", "conflict", "held", "problem", "unsatisfiable"] {
        assert!(!after(|_, cut| insert(cut, flag, true)), "{flag}");
    }
    assert!(!after(|a, _| a.selected.failed = true));
    assert!(!after(|a, _| a.selected.files[0].state = Validity::Unknown));
    assert!(!after(
        |a, _| a.selected.files[0].row.key = Some("other".into())
    ));
    assert!(!after(|a, _| {
        insert(&mut a.status, "daemon", object! {"state"=>"down"});
    }));
}

#[test]
fn what_the_disk_or_the_list_tells_against_it_drops_it() {
    assert!(!after(
        |a, _| a.selected.unseen = vec![unseen::Edit::of("data.txt")]
    ));
    assert!(!after(|a, _| a.selected.holds[1] = Some("{}".into())));
    // Another file reads a named path, also where not all readers are known,
    // or one of them reads it no more.
    for pending in [false, true] {
        assert!(!after(|a, _| {
            let mut other = current(false).selected.files.remove(0);
            other.row.test_file = TestFileRef::new("", "z.test.mjs");
            a.selected.files.push(other);
            a.selected.readers_pending = pending;
        }));
    }
    assert!(!after(|a, _| {
        a.selected.files.pop();
    }));
    assert!(!after(|a, _| a.selected.unmatched.push("data.txt".into())));
    assert!(!after(|a, _| a.selected.not_run.push("data.txt".into())));
    for flag in ["runnerPartPending", "awaitingInstall"] {
        assert!(!after(|a, _| insert(&mut a.status, flag, true)), "{flag}");
    }
    assert!(!after(|a, _| insert(
        &mut a.status,
        "testFilesListed",
        false
    )));
}

#[test]
fn a_run_that_ended_without_a_result_drops_it() {
    for state in [Validity::Stale, Validity::Unknown] {
        let ended = |a: &mut Answer, _: &mut Value| a.selected.files[1].state = state;
        assert!(!looked(ended, true));
        // Only the daemon knows what is queued. A look that did not hear it
        // reads such a file as not current.
        assert!(looked(ended, false));
    }
}
