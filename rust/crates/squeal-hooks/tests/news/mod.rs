use squeal_hooks::news::{Kind::*, Observation, Outcome::*, TempRoots, transition};

#[test]
fn skip_never_erases_a_told_failure() {
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let failure = Observation {
        outcome: Fail,
        fingerprint: Some("A".into()),
    };
    assert_eq!(
        transition(&roots, Some(&failure), &Observation::new(Skip)),
        None
    );
    assert_eq!(
        transition(&roots, Some(&failure), &Observation::new(Pass)),
        Some(FailToPass)
    );
}

use squeal_hooks::news::{
    CheckId, History, Kind, Mark, Outcome, Patch, Snapshot, State, Unread, Validity, View, plan,
};

fn state(name: &str, outcome: Outcome, fp: Option<&str>) -> State {
    State {
        check: CheckId::Test {
            project: "".into(),
            test_path: "x.ts".into(),
            full_name: name.into(),
        },
        seen: Observation {
            outcome,
            fingerprint: fp.map(Into::into),
        },
        validity: Validity::Current,
        observed_at: Some(7),
        summary: fp.map(Into::into),
        evidence: Default::default(),
        history: vec![],
        baseline: None,
        born: Some(1),
    }
}

fn prepare(view: &[View], states: &[State], peek: bool) -> (Vec<Kind>, Patch) {
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let snapshot = Snapshot {
        roots: &roots,
        fresh: true,
        changes: None,
        revision: 7,
        at: 8,
        view,
        states,
        mark: None,
        high_mark: None,
        passes: false,
    };
    let p = if peek {
        plan(&snapshot, Some(&|e| e.kind == PassToFail))
    } else {
        plan(&snapshot, None)
    };
    (p.entries.iter().map(|e| e.kind).collect(), p.patch)
}

fn accept(view: &mut Vec<View>, patch: Patch) {
    view.retain(|v| {
        !patch.removals.contains(&v.check) && !patch.writes.iter().any(|w| w.check == v.check)
    });
    view.extend(patch.writes);
}

/// A plan of some test files alone does not say that nothing fails any more
/// (032-662).
#[test]
fn failures_of_unread_files_are_counted_beside_recovered_tests() {
    use squeal_hooks::news::{Context, render};
    let files = ["a", "b", "c", "d", "e", "f"];
    let of = |file: &str, outcome| {
        let mut s = state("t", outcome, (outcome == Fail).then_some("A"));
        s.check = CheckId::Test {
            project: "".into(),
            test_path: file.into(),
            full_name: "t".into(),
        };
        s
    };
    let view = files.map(|f| View {
        check: of(f, Fail).check,
        seen: of(f, Fail).seen,
        told_at: 1,
    });
    let states = files.map(|f| of(f, Pass));
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let snapshot = Snapshot {
        roots: &roots,
        fresh: true,
        changes: None,
        revision: 7,
        at: 8,
        view: &view,
        states: &states,
        mark: None,
        high_mark: None,
        passes: false,
    };
    let text = |files, checks| {
        let context = Context {
            unread_failing: Unread { files, checks },
            ..Default::default()
        };
        let text = render(&plan(&snapshot, None), &"sq".into(), 9000, &context);
        text.unwrap().as_str().unwrap().to_owned()
    };
    assert!(text(0, 0).contains("still failing: 0"), "{}", text(0, 0));
    // The names of more files than recovered would be the longer list.
    let many = text(files.len(), 7000);
    assert!(!many.contains("still failing"), "{many}");
    assert!(many.contains(files[0]), "{many}");
    let text = text(2, 7);
    let still = "still failing: 7\n      7 checks in test files not read for this message";
    assert!(text.contains(still), "{text}");
}

#[test]
fn lost_peek_consumes_nothing_and_a_late_vote_records_only_what_was_shown() {
    let mut a = prepare(
        &[],
        &[state("x", Pass, None), state("y", Fail, Some("Y"))],
        false,
    )
    .1
    .writes;
    let mut b = a.clone();
    let regression = [state("x", Fail, Some("A")), state("y", Pass, None)];
    let (news, lost) = prepare(&a, &regression, true);
    assert_eq!(news, [PassToFail]);
    assert_eq!(lost.writes.len(), 1);
    let (_, retry) = prepare(&a, &regression, true);
    assert_eq!(retry, lost);
    let recovered = [state("x", Pass, None), state("y", Pass, None)];
    accept(&mut a, retry);
    assert_eq!(prepare(&a, &regression, true).1, Patch::default());
    let (news, patch) = prepare(&a, &recovered, false);
    assert_eq!(news, [FailToPass, FailToPass]);
    accept(&mut a, patch);
    assert_eq!(prepare(&a, &recovered, false).1, Patch::default());
    let (news, patch) = prepare(&b, &recovered, false);
    assert_eq!(news, [FailToPass]); // B never heard x's failure.
    assert_eq!(patch.writes[0].check, recovered[1].check);
    accept(&mut b, patch);
    assert_eq!(prepare(&b, &recovered, false).1, Patch::default());
}

#[test]
fn changed_failure_once_and_retirement_is_not_recovery() {
    let mut view = vec![];
    for (state, expected) in [
        (state("x", Pass, None), None),
        (state("x", Fail, Some("port 3000 @ x")), Some(PassToFail)),
        (state("x", Fail, Some("port <port> @ x")), None),
        (state("x", Skip, None), None),
        (state("x", Fail, Some("B")), Some(FailChanged)),
        (state("x", Unknown, None), Some(ToUnknown)),
        (state("x", Pass, None), None),
        (state("x", Fail, Some("B")), Some(FirstSeenFail)),
    ] {
        let (news, patch) = prepare(&view, &[state], false);
        assert_eq!(news, expected.as_slice());
        accept(&mut view, patch);
    }
    let (news, patch) = prepare(&view, &[], false);
    assert_eq!(news, [FailRetired]);
    accept(&mut view, patch);
    assert_eq!(prepare(&view, &[], false).1, Patch::default());
}

#[test]
fn a_told_failure_is_new_again_only_after_a_pass_that_is_newer() {
    let steps = |steps: &[(Option<Outcome>, Kind, Option<&str>)]| {
        let mut x = state("x", Fail, Some("A"));
        x.history = (steps.iter().zip(9..))
            .map(|((from, kind, fp), at)| History {
                from: *from,
                to: Observation {
                    outcome: match kind {
                        FailToPass => Pass,
                        ToUnknown => Unknown,
                        _ => Fail,
                    },
                    fingerprint: fp.map(Into::into),
                },
                kind: *kind,
                at,
            })
            .collect();
        x
    };
    let told = [View {
        check: steps(&[]).check,
        seen: steps(&[]).seen,
        told_at: 3,
    }];
    let a = Some("A");
    let passed = (Some(Fail), FailToPass, None);
    let unknown = |from| (Some(from), ToUnknown, None);
    let again = (Some(Unknown), FirstSeenFail, a);
    // A skip leaves no step of its own, only the `from` of the next one.
    let unskipped = (Some(Skip), FirstSeenFail, a);
    for (x, expected) in [
        (steps(&[passed, unskipped]), Some(11)),
        (steps(&[passed, unknown(Pass), unskipped]), Some(12)),
        (steps(&[(Some(Pass), PassToFail, a), unskipped]), Some(11)),
        (steps(&[unskipped]), None),
        (steps(&[unknown(Fail), unskipped]), None),
        (steps(&[]), None),
        (steps(&[passed, (Some(Pass), PassToFail, a)]), Some(11)),
        (steps(&[passed, unknown(Pass), again]), Some(12)),
        (steps(&[unknown(Fail), again]), None),
        (
            steps(&[
                (Some(Fail), FailChanged, Some("B")),
                (Some(Fail), FailChanged, a),
            ]),
            None,
        ),
    ] {
        let last = x.history.last().map(|h| h.at + 1);
        let (news, patch) = prepare(&told, &[x], false);
        assert_eq!(news, expected.map(|_| PassToFail).as_slice());
        // The snapshot is of time 8. The failure in it is stamped later.
        let at: Vec<_> = patch.writes.iter().map(|w| w.told_at + 1).collect();
        assert_eq!(at, expected.as_slice());
        assert!(expected.is_none() || expected == last);
    }
}

/// Where no hook could prove that the check was gone, nobody was told of that.
#[test]
fn a_told_failure_whose_check_was_gone_since_is_a_new_one() {
    let mut x = state("x", Fail, Some("A"));
    x.history = vec![History {
        from: None,
        to: x.seen.clone(),
        kind: FirstSeenFail,
        at: 9,
    }];
    let told = |outcome, fp: Option<&str>| View {
        check: x.check.clone(),
        seen: Observation {
            outcome,
            fingerprint: fp.map(Into::into),
        },
        told_at: 3,
    };
    let mut view = [told(Fail, Some("A"))];
    let (news, patch) = prepare(&view, &[x.clone()], false);
    assert_eq!(news, [FirstSeenFail]);
    // Told now, with its last step, so the next read has no step of it.
    assert_eq!(patch.writes[0].told_at, 9);
    // Skipped now, or not proved: what was told stays.
    let mut other = x.clone();
    other.seen = Observation::new(Skip);
    assert_eq!(prepare(&view, &[other], false), (vec![], Patch::default()));
    let mut other = x.clone();
    other.evidence.unproved = true;
    assert_eq!(prepare(&view, &[other], false), (vec![], Patch::default()));
    view[0] = patch.writes[0].clone();
    x.history.clear();
    assert_eq!(prepare(&view, &[x], false), (vec![], Patch::default()));
}

/// After the return it passed and failed, or it failed with another text.
#[test]
fn a_returned_failure_is_told_as_what_happened_last() {
    let step = |from, kind, to: Option<&str>, at| History {
        from,
        to: match to {
            Some(fp) => state("x", Fail, Some(fp)).seen,
            None => Observation::new(Pass),
        },
        kind,
        at,
    };
    let view = [View {
        check: state("x", Fail, None).check,
        seen: state("x", Fail, Some("A")).seen,
        told_at: 3,
    }];
    let back = step(None, FirstSeenFail, Some("A"), 9);
    for (history, expected) in [
        (
            vec![
                back.clone(),
                step(Some(Fail), FailToPass, None, 10),
                step(Some(Pass), PassToFail, Some("A"), 11),
            ],
            PassToFail,
        ),
        (vec![step(None, FirstSeenFail, Some("B"), 9)], FailChanged),
    ] {
        let mut x = state("x", Fail, None);
        x.seen = history.last().unwrap().to.clone();
        x.history = history;
        assert_eq!(prepare(&view, &[x], false).0, [expected]);
    }
}

#[test]
fn only_an_unrestricted_silent_first_pass_can_advance_the_mark() {
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let states = [state("x", Pass, None)];
    let snapshot = Snapshot {
        roots: &roots,
        fresh: true,
        changes: None,
        revision: 7,
        at: 8,
        view: &[],
        states: &states,
        mark: None,
        high_mark: Some(3),
        passes: false,
    };
    assert_eq!(plan(&snapshot, Some(&|_| true)).patch, Patch::default());
    let patch = plan(&snapshot, None).patch;
    assert!(patch.writes.is_empty());
    assert_eq!(patch.advance, Some(Mark { mark: 3, at: 8 }));
    let failed = [state("x", Fail, Some("first"))];
    let snapshot = Snapshot {
        mark: patch.advance,
        states: &failed,
        ..snapshot
    };
    assert_eq!(plan(&snapshot, None).entries[0].kind, PassToFail);
    let snapshot = Snapshot {
        high_mark: None,
        passes: false,
        ..snapshot
    };
    assert_eq!(plan(&snapshot, None).entries[0].kind, FirstSeenFail);
}

#[test]
fn withdrawn_keys_cannot_speak_as_current_even_at_the_same_revision() {
    let mut x = state("x", Fail, Some("A"));
    assert_eq!(x.effective_validity(true), Validity::Stale);
    x.evidence.current_key = Some("k".into());
    x.evidence.result_key = Some("k".into());
    assert_eq!(x.effective_validity(true), Validity::Current);
    assert_eq!(x.effective_validity(false), Validity::Stale);
    x.evidence.current_key = None;
    assert_eq!(x.effective_validity(true), Validity::Stale);
}

#[test]
fn dependency_warning_needs_hashes_and_a_local_node_runner_failure() {
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let mut x = state("x", Fail, Some("A"));
    let read = |s: &State, installed| {
        let snapshot = Snapshot {
            roots: &roots,
            fresh: true,
            changes: None,
            revision: 7,
            at: 8,
            view: &[],
            states: std::slice::from_ref(s),
            mark: None,
            high_mark: None,
            passes: false,
        };
        plan(&snapshot, None).dependencies_installed(installed)
    };
    x.evidence.runner = Some("pytest".into());
    assert_eq!(read(&x, Some(false)), None);
    x.evidence.runner = Some("node-test".into());
    assert_eq!(read(&x, None), None);
    assert_eq!(read(&x, Some(false)), Some(false));
    x.seen.outcome = Pass;
    assert_eq!(read(&x, Some(false)), None);
}

#[test]
fn a_foreign_key_start_change_or_missing_scan_proves_nothing_about_imports() {
    use squeal_hooks::news::{Changes, Closure};
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let mut x = state("x", Fail, Some("A"));
    x.evidence.current_key = Some("mine".into());
    x.evidence.closure = Some(Closure {
        paths: vec!["src/a".into()],
        peer_key: Some(Some("other".into())),
    });
    let read = |s: &State, changes: &Changes| {
        let snapshot = Snapshot {
            roots: &roots,
            fresh: true,
            changes: Some(changes),
            revision: 7,
            at: 8,
            view: &[],
            states: std::slice::from_ref(s),
            mark: None,
            high_mark: None,
            passes: false,
        };
        plan(&snapshot, None).entries.remove(0).facts.touched
    };
    let mut changes = Changes::default();
    changes.changed.insert("src/a".into());
    assert_eq!(read(&x, &changes), None);
    x.evidence.current_key = Some("other".into());
    assert_eq!(read(&x, &changes), Some(vec!["src/a".into()]));
    changes.unknown.insert("src/a".into());
    assert_eq!(read(&x, &changes), None);
    let mut changes = Changes::default();
    assert_eq!(read(&x, &changes), None);
    changes.sees_every_change = true;
    assert_eq!(read(&x, &changes), Some(vec![]));
}

#[test]
fn a_newer_run_and_a_different_key_cannot_supply_retry_evidence() {
    use squeal_hooks::news::{Flaky, PassedRetry, RetryReason};
    let roots = TempRoots::new(&["/fixture/tmp"]);
    let mut x = state("x", Pass, None);
    let view = [View {
        check: x.check.clone(),
        seen: Observation::new(Fail),
        told_at: 3,
    }];
    x.evidence.current_key = Some("key".into());
    x.evidence.flaky = Some(Flaky {
        key: "key".into(),
        recovered: true,
        no_earlier_pass: false,
    });
    x.evidence.retry = Some(PassedRetry {
        key: "key".into(),
        run: "old".into(),
        reason: RetryReason::Environment,
    });
    let read = |s: &State, fresh| {
        let snapshot = Snapshot {
            roots: &roots,
            fresh,
            changes: None,
            revision: 7,
            at: 8,
            view: &view,
            states: std::slice::from_ref(s),
            mark: None,
            high_mark: None,
            passes: false,
        };
        let p = plan(&snapshot, None);
        let f = &p.entries[0].facts;
        (f.flaky.is_some(), f.retry)
    };
    for (run, key, expected) in [
        ("new", "key", (true, None)),
        ("old", "key", (true, Some(RetryReason::Environment))),
        ("old", "next", (false, None)),
    ] {
        x.evidence.current_run = Some(run.into());
        // Also where no engine confirms the result (032-904).
        for fresh in [true, false] {
            x.evidence.current_key = fresh.then(|| key.into());
            x.evidence.result_key = Some(key.into());
            assert_eq!(read(&x, fresh), expected, "{run} {key} {fresh}");
        }
    }
}
