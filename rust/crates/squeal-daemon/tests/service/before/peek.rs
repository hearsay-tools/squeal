use super::*;
use squeal_hooks::{
    ReportId,
    news::{self, Kind::*},
};

// Read the next unrestricted test delta, without claiming it on behalf of 118.
fn owed(f: &Fixture) -> Vec<news::Kind> {
    recorded(&f.service.scratch, &f.settings)
}

pub(super) fn recorded(scratch: &Scratch, settings: &Settings) -> Vec<news::Kind> {
    let worktree = squeal_keys::files::worktree_id(settings.root.to_str().unwrap());
    let at = hooks::now().unwrap();
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let c = Key::new(&worktree, "s", "main")?.resolve(tx)?.unwrap();
        let read = crate::test_news::read(tx, &c, at, None)?;
        let roots = news::TempRoots::new::<&str>(&[]);
        let snapshot = read.snapshot(&roots);
        Ok(news::plan(&snapshot, None)
            .entries
            .iter()
            .map(|e| e.kind)
            .collect())
    })
    .unwrap()
}

pub(super) fn change(f: &Fixture, h: &Handle, text: &str) {
    let old = h.hook_status(end()).unwrap().revision;
    fs::write(f.settings.root.join("x.test.mjs"), text).unwrap();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            e.revision > old
                && e.files.first().is_some_and(|file| {
                    file.phase == Some(squeal_scheduler::Phase::Settled)
                        && file
                            .known
                            .as_ref()
                            .is_some_and(|r| r.run.revision == e.revision)
                })
        })
    });
}

pub(super) fn vote(
    f: &Fixture,
    id: &str,
    report: ReportId,
    accepted: bool,
) -> Result<Reply, Refusal> {
    let mut call = prepare("main", None);
    call.action = Action::Verdict { report, accepted };
    send(&f.service, &f.settings, id, call)
}

pub(super) const BROKEN: &str = "import test from 'node:test';test('works',()=>{throw Error('broke')});test('new',()=>{throw Error('first')});";

#[test]
#[ignore = "requires paired Node executables"]
fn rejected_then_accepted_regression_leaves_first_failure_and_later_recovery_owed() {
    let mut f = Fixture::new();
    configure(&mut f.settings);
    let s = &f.service;
    let id = f.register();
    let h = ready(s, &f.settings, &id);
    open(s, &f.settings);
    change(&f, &h, BROKEN);
    let edit = || {
        send(
            s,
            &f.settings,
            &id,
            before(&f.settings, Harness::ClaudeCode, "Write", None),
        )
        .unwrap()
    };
    let deny = || {
        let Reply::Answer {
            report: Some(r),
            answer: Answer::Deny(text),
            ..
        } = edit()
        else {
            panic!("expected a held regression")
        };
        let text = text.as_str().unwrap();
        assert!(
            text.contains("works")
                && text.contains("denied this Write call")
                && !text.contains("first")
        );
        assert_eq!(state(s, &f.settings), (true, None));
        r
    };
    let first = deny();
    vote(&f, &id, first.clone(), false).unwrap();
    assert_eq!(owed(&f), [FirstSeenFail, PassToFail]);
    let second = deny();
    assert!(vote(&f, &id, first, true).is_err());
    assert_eq!(state(s, &f.settings), (true, None));
    vote(&f, &id, second, true).unwrap();
    assert_eq!(state(s, &f.settings), (false, None));
    assert_eq!(owed(&f), [FirstSeenFail]);
    change(
        &f,
        &h,
        "import test from 'node:test';test('works',()=>{});test('new',()=>{throw Error('first')});",
    );
    for _ in 0..2 {
        assert!(matches!(
            edit(),
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
        assert_eq!(owed(&f), [FirstSeenFail, FailToPass]);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn silent_pi_handoff_is_held_and_cannot_clear_a_successors_debt() {
    let mut f = Fixture::new();
    configure(&mut f.settings);
    let s = &f.service;
    let id = f.register();
    ready(s, &f.settings, &id);
    let edit = |g: &Generation| {
        let mut hook = before(&f.settings, Harness::Pi, "edit", None);
        let Action::Prepare(mut p) = hook.action else {
            unreachable!()
        };
        p.generation = Some(g.clone());
        hook.action = Action::PrepareHanded(p);
        send(s, &f.settings, &id, hook).unwrap()
    };
    let held = |g: &Generation| {
        let Reply::Answer {
            report: Some(r),
            generation: Some(seen),
            answer: Answer::Reason(None),
        } = edit(g)
        else {
            panic!("expected a held silent clear")
        };
        assert!(seen == *g);
        assert_eq!(state(s, &f.settings), (true, None));
        r
    };
    let settle = |report, accepted| {
        let mut call = prepare("main", None);
        call.harness = Harness::Pi;
        call.action = Action::Verdict { report, accepted };
        send(s, &f.settings, &id, call)
    };
    let first = start(s, &f.settings, Harness::Pi);
    settle(held(&first), false).unwrap();
    let old = held(&first);
    let next = start(s, &f.settings, Harness::Pi);
    assert!(first != next);
    let current = held(&next);
    assert!(matches!(settle(old, true), Err(Refusal::Conflict)));
    assert_eq!(state(s, &f.settings), (true, None));
    settle(current, true).unwrap();
    for _ in 0..2 {
        assert!(matches!(
            edit(&next),
            Reply::PiAnswer {
                report: None,
                answer: Answer::Reason(None),
                ..
            }
        ));
        assert_eq!(state(s, &f.settings), (false, None));
    }
}
