//! 032-604: a session starts on a store so large, or a disk so slow, that its
//! registration uses up the hook. It is told what is recorded, without a proof,
//! and hears later what its first view did not hold.
use super::*;
use std::sync::mpsc;

/// What leaves no time.
#[derive(Clone, Copy, Debug)]
enum Short {
    /// The registration would still read every check for its proof.
    Proof,
    /// The registration took so long that nothing is left to confirm it.
    Confirmation,
    Both,
}

/// Of the reads of the main writer that have a limit.
fn late(f: &Fixture, late: bool) {
    let job = Job::new("late", Priority::Edit, move |_| {
        crate::test_news::LATE.set(late);
        Ok(())
    });
    let done = f.service.writers[0].submit(job).unwrap().wait_until(end());
    assert!(matches!(done, writer::Completion::Committed(())));
}

fn registers(f: &Fixture) -> Generation {
    let source = Some("startup".into());
    lifecycle(f, Harness::ClaudeCode, "main", Origin::Start { source })
}

/// The start message, seen by the agent.
fn starts(f: &Fixture, id: &str, short: Short) -> String {
    let (g, by) = match short {
        Short::Proof => {
            late(f, true);
            let g = registers(f);
            late(f, false);
            (g, end())
        }
        Short::Confirmation | Short::Both => {
            const TOOK: Duration = Duration::from_secs(1);
            late(f, matches!(short, Short::Both));
            let (stores, hold) = mpsc::channel();
            *f.service.lifecycle.hold.lock().unwrap() = Some(hold);
            let g = thread::scope(|scope| {
                let start = scope.spawn(|| registers(f));
                thread::sleep(TOOK);
                stores.send(true).unwrap();
                start.join().unwrap()
            });
            late(f, false);
            (g, Instant::now() + TOOK * 3 / 2)
        }
    };
    let source = Some("startup".into());
    let hook = event(
        Harness::ClaudeCode,
        "main",
        Some(g),
        Event::Start { source },
    );
    let request = Request::Hook {
        registration: id.into(),
        root: f.settings.root.clone(),
        hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
    };
    let reply = Reply::decode(&f.service.dispatch(request, by).unwrap()).unwrap();
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(text),
        ..
    } = reply
    else {
        panic!("expected the start message")
    };
    vote(f, id, &hook, report, true);
    assert_eq!(owed(f, "main"), None);
    text.as_str().unwrap().into()
}

/// The news of the next tool batch, seen by the agent.
fn next(f: &Fixture, id: &str) -> Option<String> {
    let batch = Event::PostToolBatch { edited: false };
    let hook = event(Harness::ClaudeCode, "main", None, batch);
    match call(f, id, hook.clone()).unwrap() {
        Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } => {
            vote(f, id, &hook, report, true);
            Some(text.as_str().unwrap().into())
        }
        _ => None,
    }
}

const EACH: [Short; 3] = [Short::Proof, Short::Confirmation, Short::Both];

#[test]
#[ignore = "requires paired Node executables"]
fn a_start_without_time_says_that_it_tells_records() {
    for short in EACH {
        let (f, id) = live();
        let text = starts(&f, &id, short);
        let head = "SQUEAL · registered at revision 0\n\
            Recorded at revision 0; workspace not confirmed.\nKnown failures: 0; ";
        assert!(text.starts_with(head), "{text}");
        // The match is claimed only with its proof.
        let proven = text.contains("1 of 1 test file matched recorded inputs");
        assert_eq!(proven, matches!(short, Short::Confirmation), "{text}");
        assert!(
            proven || text.contains("0 of 1 test file is current"),
            "{text}"
        );
        assert_eq!(next(&f, &id), None, "{short:?}");
    }
}

/// Its hook had ended before it could tell the record.
#[test]
#[ignore = "requires paired Node executables"]
fn a_record_without_proof_is_told_by_the_next_hook() {
    let (f, id) = live();
    run(&f, &id, FAIL);
    late(&f, true);
    registers(&f);
    late(&f, false);
    let text = next(&f, &id).expect("the start message");
    assert!(
        text.contains("Recorded at revision 1; workspace not confirmed."),
        "{text}"
    );
    assert!(text.contains("FAIL  [app] x.test.mjs > works"), "{text}");
    assert_eq!(next(&f, &id), None);
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_recorded_pass_that_fails_now_is_told_once_after_a_short_start() {
    for short in EACH {
        let (f, id) = live();
        starts(&f, &id, short);
        run(&f, &id, FAIL);
        let text = next(&f, &id).expect("the failure");
        assert!(text.contains("PASS -> FAIL"), "{text}");
        assert_eq!(next(&f, &id), None, "{short:?}");
    }
}

/// The file was edited before the start, so its recorded pass is old there.
#[test]
#[ignore = "requires paired Node executables"]
fn a_failure_behind_an_old_pass_is_told_once() {
    for short in EACH {
        let (f, id) = live();
        fs::write(f.settings.root.join("x.test.mjs"), FAIL).unwrap();
        let start = starts(&f, &id, short);
        run(&f, &id, FAIL);
        let texts = [Some(start), next(&f, &id), next(&f, &id)];
        let fails = |t: &&String| t.contains("FAIL  [app] x.test.mjs > works");
        let told = texts.iter().flatten().filter(fails).count();
        assert_eq!(told, 1, "{short:?}: {texts:#?}");
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_recorded_failure_that_passes_now_is_told_once_after_a_short_start() {
    for short in EACH {
        let (f, id) = live();
        run(&f, &id, FAIL);
        let text = starts(&f, &id, short);
        assert!(
            text.contains("\nRecorded at revision 1; workspace not confirmed.\n"),
            "{text}"
        );
        assert!(text.contains("FAIL  [app] x.test.mjs > works"), "{text}");
        assert_eq!(next(&f, &id), None, "{short:?}");
        run(&f, &id, PASS);
        let text = next(&f, &id).expect("the fix");
        assert!(text.contains("FAIL -> PASS"), "{text}");
        assert_eq!(next(&f, &id), None, "{short:?}");
    }
}
