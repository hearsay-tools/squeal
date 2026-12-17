use super::*;

#[test]
#[ignore = "requires paired Node executables"]
fn paired_failure_and_renewal_confirm_the_original_seed() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    let h = Harness::ClaudeCode;
    let start = resume(&f);
    let tool = event(h, "main", None, Event::PostToolBatch { edited: false });
    for (hook, accepted) in [(&start, false), (&tool, true)] {
        let report = spoken(
            &f,
            &id,
            hook,
            &[
                "Known failures: 1",
                "is current (run on the files as they are now)",
                "FAIL",
                "works",
                "sq why",
            ],
        );
        assert_eq!(owed(&f, "main"), Some(false));
        vote(&f, &id, hook, report, accepted);
    }
    assert_eq!(owed(&f, "main"), None);
    for _ in 0..2 {
        assert!(matches!(
            call(&f, &id, tool.clone()),
            Ok(Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            })
        ));
    }
}

fn resume(f: &Fixture) -> Hook {
    event(
        Harness::ClaudeCode,
        "main",
        Some(open(&f.service, &f.settings)),
        Event::Start {
            source: Some("resume".into()),
        },
    )
}

fn recorded(text: &squeal_json::JsString) {
    let t = text.as_str().unwrap();
    assert!(
        t.contains("Recorded at revision 1; workspace not confirmed.")
            && t.contains("Known failures: 1 (1 test); 1 of 1 test file matched recorded inputs.")
            && t.contains("FAIL  [app] x.test.mjs > works")
            && t.contains("Full output: sq why '[app] x.test.mjs > works'")
            && !t.contains("as they are now")
            && !t.contains("stale"),
        "{t}"
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_publication_pays_the_original_failure_then_reports_recovery_once() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    let start = resume(&f);
    run(&f, &id, PASS);
    let Reply::Answer {
        report: Some(r),
        answer: Answer::Context(text),
        ..
    } = call(&f, &id, start.clone()).unwrap()
    else {
        panic!("expected registration")
    };
    recorded(&text);
    vote(&f, &id, &start, r, true);
    let tool = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: false },
    );
    let r = spoken(&f, &id, &tool, &["works", "FAIL -> PASS"]);
    vote(&f, &id, &tool, r, true);
    for _ in 0..2 {
        assert!(matches!(
            call(&f, &id, tool.clone()),
            Ok(Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            })
        ));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn same_revision_republication_does_not_confirm_a_pi_seed() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    let source = Some("resume".into());
    let g = lifecycle(
        &f,
        Harness::Pi,
        "main",
        Origin::Start {
            source: source.clone(),
        },
    );
    let start = event(
        Harness::Pi,
        "main",
        Some(g.clone()),
        Event::Start { source },
    );
    let h = f
        .service
        .registry
        .lock()
        .unwrap()
        .active(&f.settings.root, &id, end())
        .unwrap()
        .handle
        .clone();
    let before = h.published(end()).unwrap();
    assert_eq!(before.revision, 1);
    let stamp = || {
        writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(
                "SELECT value FROM meta WHERE key='dev.ledger.'||?||'.stamp'",
                [&before.worktree],
                |row| row.get::<_, String>(0),
            )
        })
        .unwrap()
    };
    let original = stamp();
    let later = h.evidence(end()).unwrap();
    assert_eq!(later.revision, before.revision);
    assert_eq!(later.files, before.files);
    assert_ne!(original, stamp());
    assert!(!h.confirm(&before, end()).unwrap());
    let Reply::PiAnswer {
        report: Some(r),
        answer: Answer::Text(Some(text)),
        registration: PiRegistration::Included,
        ..
    } = call(&f, &id, start.clone()).unwrap()
    else {
        panic!("expected recorded Pi header")
    };
    recorded(&text);
    vote(&f, &id, &start, r, false);
    let next = event(Harness::Pi, "main", Some(g.clone()), Event::Run);
    let Reply::Renewed {
        prior,
        generation,
        report,
        answer: Answer::Run {
            primer: Some(_),
            news: Some(text),
        },
    } = call(&f, &id, next.clone()).unwrap()
    else {
        panic!("expected renewed Pi header")
    };
    assert!(prior == g && generation != g);
    assert!(text.as_str().unwrap().contains(
        "Known failures: 1 (1 test); all 1 test file is current (run on the files as they are now)."
    ), "{text:?}");
    vote(&f, &id, &next, report, true);
    assert_eq!(owed(&f, "main"), None);
}

#[test]
#[ignore = "requires paired Node executables"]
fn history_uses_recorded_results_without_an_engine() {
    use crate::service::{HistoryAccess, HistoryRequest};
    let (f, id) = live();
    run(&f, &id, FAIL);
    f.service.unregister(&f.settings.root, &id, end()).unwrap();
    let start = resume(&f);
    let history = HistoryAccess(&f.service);
    let mut epoch = String::new();
    let answer = history
        .admit(
            &f.settings,
            &start,
            HistoryRequest::Prepare(None),
            end(),
            |ctx| {
                epoch = ctx.epoch().to_owned();
                let ctx = ctx.call()?;
                let step = hooks::drive::Step::take(ctx, &start)?;
                Ok(step.paired(ctx, false)?.encode()?)
            },
        )
        .unwrap();
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(text),
        ..
    } = Reply::decode(&answer).unwrap()
    else {
        panic!("expected history header")
    };
    recorded(&text);
    let reject = Hook {
        action: Action::Verdict {
            report,
            accepted: false,
        },
        ..start.clone()
    };
    history
        .admit(
            &f.settings,
            &reject,
            HistoryRequest::Bound(&epoch),
            end(),
            |ctx| Ok(hooks::drive(ctx.call()?, &reject)?.encode()?),
        )
        .unwrap();
    assert_eq!(owed(&f, "main"), Some(false));
}

#[test]
#[ignore = "requires paired Node executables"]
fn prepublication_without_a_stable_cut_is_not_a_failed_cut() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    f.service.unregister(&f.settings.root, &id, end()).unwrap();
    let start = resume(&f);
    // Start the engine with its initial writer still blocked. Reading the
    // original debt must neither wait on publication nor force discovery.
    let release = f.stall();
    let id = f.register();
    let result = call(&f, &id, start.clone());
    release.send(()).unwrap();
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(also),
        ..
    } = result.unwrap()
    else {
        panic!("expected prepublication header")
    };
    recorded(&also);
    vote(&f, &id, &start, report, true);
    assert_eq!(owed(&f, "main"), None);
}

#[path = "admission.rs"]
mod admission;
