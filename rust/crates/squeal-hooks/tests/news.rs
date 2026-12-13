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
    CheckId, Kind, Mark, Outcome, Patch, Snapshot, State, Validity, View, plan,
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
