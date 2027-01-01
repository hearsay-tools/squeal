use super::fixture::*;
use squeal_engine::outcomes::*;
use squeal_json::{Value, array, object};
use squeal_store::repos::TestFileRef;

#[test]
fn partial_report_preserves_only_proven_complete_files() {
    let mut t = Tree::new("partial");
    let cancelled = pass();
    let timeout = with(pass(), "end", "timed-out");
    let crash = with(pass(), "end", "crashed");
    for (i, (completion, missing)) in [
        (Completion::Report(&timeout), Decision::TimedOut),
        (Completion::Cancelled(Some(&cancelled)), Decision::Cancelled),
        (Completion::Report(&crash), Decision::Unknown),
        (Completion::Report(&cancelled), Decision::Missing),
    ]
    .into_iter()
    .enumerate()
    {
        let seq = i as u64;
        let other = Selection::new(TestFileRef::new("other", "test.js"), "key", t.inputs());
        t.out
            .start(seq, "partial", &t.ledger, vec![t.select(), other])
            .unwrap();
        let batch = t.finish(seq, completion);
        assert_eq!(batch.files[0].decision, Decision::Accepted);
        assert_eq!(batch.files[1].decision, missing);
        assert!(batch.files[1].states.is_empty());
    }
}

/// 032-551: one report of a lane that kept a result, left a file for a run
/// here and could not run the third at all. Each keeps its own fate.
#[test]
fn a_returned_file_is_queued_whatever_stopped_its_siblings() {
    let mut t = Tree::new("returned");
    let named = |name: &str| TestFileRef::new(name, "test.js");
    let reasons = array![
        object! {"kind"=>"cancelled"},
        object! {"kind"=>"remote-refused"}
    ];
    let outage = object! {"kind"=>"several","reasons"=>reasons};
    for (seq, (reason, lost)) in [
        (object! {"kind"=>"cancelled"}, Decision::Cancelled),
        (outage, Decision::Unknown),
    ]
    .into_iter()
    .enumerate()
    {
        let seq = seq as u64;
        let mut files = vec![t.select()];
        files.extend(["back", "refused"].map(|n| Selection::new(named(n), "key", t.inputs())));
        t.out.start(seq, "returned", &t.ledger, files).unwrap();
        let report = with(pass(), "returned", array![named("back").json()]);
        let report = with(report, "notRun", reason);
        let batch = t.finish(seq, Completion::Cancelled(Some(&report)));
        let decisions: Vec<_> = batch.files.iter().map(|f| f.decision).collect();
        assert_eq!(decisions, [Decision::Accepted, Decision::Cancelled, lost]);
    }
}

#[test]
fn a_completed_envelope_never_proves_a_missing_check_or_an_incomplete_file() {
    let mut t = Tree::new("missing");
    let r = pass()["results"][0].clone();
    let reference = object! {"testFile"=>file().json()};
    let cases = [
        (with(pass(), "completedFiles", array![]), Decision::Missing),
        (
            with(pass(), "withheld", array![file().json()]),
            Decision::Unstable,
        ),
        (
            with(pass(), "focused", array![reference.clone()]),
            Decision::Focused,
        ),
        (
            with(pass(), "startupFailure", reference),
            Decision::NotStarted,
        ),
        (with(pass(), "notRun", "unreachable"), Decision::NotStarted),
        (
            with(
                pass(),
                "completedFiles",
                array![file().json(), file().json()],
            ),
            Decision::Invalid,
        ),
        (
            with(pass(), "results", array![r.clone(), r.clone()]),
            Decision::Invalid,
        ),
        (
            with(pass(), "results", array![with(r, "outcome", "running")]),
            Decision::Invalid,
        ),
        (
            with(pass(), "results", array![Value::Null]),
            Decision::Invalid,
        ),
        (
            with(
                pass(),
                "completedFiles",
                array![TestFileRef::new("", "wrong").json()],
            ),
            Decision::Invalid,
        ),
    ];
    for (seq, (report, decision)) in cases.into_iter().enumerate() {
        let out = t.run(seq as u64, &report);
        assert_eq!(out.decision, decision, "{report}");
        assert!(out.states.is_empty());
    }
}

/// 032-915, TS `recordsForFile`: the file loaded, and that is its one result.
#[test]
fn a_file_without_a_test_passes_unless_it_failed_to_load() {
    let mut t = Tree::new("empty");
    t.run(0, &pass());
    let empty = with(pass(), "results", array![]);
    let out = t.run(1, &empty);
    assert_eq!(out.decision, Decision::Accepted);
    let said: Vec<_> = out.states.iter().map(|s| (&s.check, s.outcome)).collect();
    assert_eq!(said, [(&Check::File, Outcome::Pass)]);
    assert_eq!(out.retired, [Check::Test("works".into())]);
    let error = object! {"message"=>"no such module","name"=>"Error","stack"=>Value::Null,"location"=>Value::Null,"diff"=>Value::Null};
    let errors = array![object! {"testFile"=>file().json(),"errors"=>array![error]}];
    let out = t.run(2, &with(empty.clone(), "fileErrors", errors));
    assert_eq!(out.decision, Decision::Accepted);
    assert_eq!(out.states[0].outcome, Outcome::Fail);
    // An unfinished one says nothing.
    let out = t.run(3, &with(empty, "completedFiles", array![]));
    assert_eq!(out.decision, Decision::Missing);
    assert!(out.states.iter().all(|s| s.outcome == Outcome::Unknown));
}

#[test]
fn completion_without_a_report_cannot_be_a_pass() {
    let mut t = Tree::new("terminal");
    for (seq, (end, decision)) in [
        (Completion::Lost, Decision::Lost),
        (Completion::Cancelled(None), Decision::Cancelled),
        (Completion::TimedOut(None), Decision::TimedOut),
        (Completion::NotStarted, Decision::NotStarted),
    ]
    .into_iter()
    .enumerate()
    {
        t.start(seq as u64);
        assert_eq!(t.finish(seq as u64, end).files[0].decision, decision);
        assert!(t.out.known(&t.ledger, &file()).is_none());
    }
}

#[test]
fn runtime_and_environment_growth_are_not_named_by_the_selected_key() {
    let mut t = Tree::new("growth");
    let observed = |path| {
        array![object! {"testFile"=>file().json(), "paths"=>array![path],"directories"=>array![]}]
    };
    assert_eq!(
        t.run(1, &with(pass(), "observed", observed("helper")))
            .decision,
        Decision::Accepted
    );
    assert_eq!(
        t.run(2, &with(pass(), "observed", observed("new")))
            .decision,
        Decision::Unstable
    );
    let env = array![object! {"project"=>"", "paths"=>array!["new"]}];
    assert_eq!(
        t.run(3, &with(pass(), "environmentObserved", env)).decision,
        Decision::Unstable
    );
}

#[test]
fn remote_machine_names_alone_never_prove_the_executed_inputs() {
    let mut t = Tree::new("remote");
    let remote = with(pass(), "remote", "worker");
    assert_eq!(t.run(1, &remote).decision, Decision::UnprovedRemote);
    let file_remote = array![object! {"testFile"=>file().json(),"remote"=>"worker"}];
    let split = with(pass(), "fileRemotes", file_remote);
    let missing = with(
        remote.clone(),
        "remoteRuntimeUnmade",
        array![object! {"testFile"=>file().json(),"paths"=>array!["runtime"]}],
    );
    let core = with(remote.clone(), "executedCore", object! {});
    for (i, report) in [&remote, &split, &missing, &core].into_iter().enumerate() {
        let seq = i as u64 + 2;
        t.out
            .start(
                seq,
                "remote",
                &t.ledger,
                vec![t.select().on_remote("worker")],
            )
            .unwrap();
        let batch = t.settle(seq, Completion::Report(report), |_| {
            Some(if seq == 2 {
                Current::local("key")
            } else {
                Current::verified_remote("key", "worker")
            })
        });
        if seq == 3 {
            assert_eq!(batch.files[0].decision, Decision::Accepted);
            assert_eq!(t.known().remote.as_deref(), Some("worker"));
        } else {
            assert_eq!(batch.files[0].decision, Decision::UnprovedRemote);
        }
    }
}

#[test]
fn a_skip_without_a_known_test_is_not_a_file_pass_and_a_remote_runtime_row_is_not_local() {
    let mut t = Tree::new("no-tests");
    let skipped = with(
        with(pass(), "results", array![]),
        "skippedFiles",
        array![object! {"testFile"=>file().json(),"reason"=>"todo"}],
    );
    let out = t.run(1, &skipped);
    assert_eq!(out.states[0].outcome, Outcome::Skip);
    let reported = with(
        pass(),
        "remoteRuntimeUnmade",
        array![object! {"testFile"=>file().json(),"paths"=>array![]}],
    );
    assert_eq!(t.run(2, &reported).decision, Decision::UnprovedRemote);
}

/// The scheduler says after which run the file rests.
#[test]
fn a_refusal_before_a_rest_names_the_file_why_and_until_when() {
    let mut t = Tree::new("given-up");
    let observed = |field: &str, path: &str| {
        let row = object! {"testFile"=>file().json(), "paths"=>array![],"directories"=>array![]};
        with(pass(), "observed", array![with(row, field, array![path])])
    };
    let last = |t: &mut Tree, seq: u64, report: &Value, key: Option<&str>| {
        t.start(seq);
        let rest = Rest {
            previous: Default::default(),
            names: false,
            itself: false,
            runs: seq as u32,
            next: Next::At(86_400_000 + 45_296_789),
            outside: vec![],
            listings: vec![],
        };
        t.out.rests(seq, [(file(), rest)].into());
        let report = Completion::Report(report);
        match key {
            Some(key) => t.settle(seq, report, |_| Some(Current::local(key))),
            None => t.finish(seq, report),
        }
        .files
        .remove(0)
    };
    let rewrote = observed("rewritten", "helper");
    assert_eq!(last(&mut t, 1, &pass(), None).decision, Decision::Accepted);
    for seq in 2..6 {
        assert!(t.run(seq, &rewrote).states.is_empty());
    }
    // Also if the key moved meanwhile.
    let moved = last(&mut t, 6, &rewrote, Some("other"));
    assert_eq!(moved.decision, Decision::Stale);
    assert!(!moved.states.is_empty());
    assert_eq!(t.run(7, &pass()).decision, Decision::Accepted);
    for (seq, report, reason) in [
        (
            8,
            &rewrote,
            "inputs changed during 8 runs in a row (helper); next run not before 12:34:56 UTC",
        ),
        (
            10,
            &observed("paths", "new"),
            "10 runs in a row read paths no earlier run had read (new); next run not before 12:34:56 UTC",
        ),
    ] {
        let out = last(&mut t, seq, report, None);
        assert_eq!(out.decision, Decision::Unstable);
        assert!(out.states.iter().any(|s| s.check == Check::File));
        for state in &out.states {
            assert_eq!(state.outcome, Outcome::Unknown);
            assert_eq!(state.summary.as_ref().unwrap().to_string_lossy(), reason);
        }
        assert_eq!(t.known().key, None);
        assert_eq!(t.run(seq + 1, &pass()).decision, Decision::Accepted);
    }
    for (seq, commit, moment) in [(12, false, ""), (14, true, "at the next commit or ")] {
        t.start(seq);
        let next = Next::Group {
            name: "suite".into(),
            commit,
        };
        let rest = Rest {
            previous: Default::default(),
            names: false,
            itself: false,
            runs: 3,
            next,
            outside: vec!["/work/dep/run.log".into()],
            listings: vec![],
        };
        t.out.rests(seq, [(file(), rest)].into());
        let out = t.finish(seq, Completion::Report(&rewrote)).files.remove(0);
        let told = out.states[0].summary.as_ref().unwrap().to_string_lossy();
        assert_eq!(
            told,
            format!(
                "inputs changed during 3 runs in a row (/work/dep/run.log, helper); \
                 it runs again only {moment}when you ask (`squeal run suite`)"
            )
        );
        assert_eq!(t.run(seq + 1, &pass()).decision, Decision::Accepted);
    }
}

#[test]
fn a_runtime_proof_needs_unique_rows_and_an_array_of_paths() {
    let mut t = Tree::new("bad-proof");
    let row = object! {"testFile"=>file().json(),"paths"=>array![]};
    for (n, rows) in [
        array![row.clone(), row.clone()],
        array![with(row.clone(), "paths", true)],
        array![with(row, "paths", array![false])],
    ]
    .into_iter()
    .enumerate()
    {
        let report = with(pass(), "remoteRuntimeUnmade", rows);
        assert_eq!(t.run(n as u64 + 1, &report).decision, Decision::Invalid);
    }
}
