//! 032-545: the engine lists, or drives a long catch-up, and does not answer
//! a hook in time. The hook still answers within its 1.8 s, with recorded
//! results. The target's configured git holds the engine's thread.
use super::*;
use std::{os::unix::fs::PermissionsExt, path::PathBuf};

const GIT: &str = r#"#!/bin/sh
while [ -e "$0.busy" ]; do /bin/sleep 0.01; done
exec /usr/bin/git "$@"
"#;

fn batch(f: &Fixture, id: &str) -> (Option<String>, Duration) {
    let hook = event(
        Harness::ClaudeCode,
        "main",
        None,
        Event::PostToolBatch { edited: false },
    );
    let request = Request::Hook {
        registration: id.into(),
        root: f.settings.root.clone(),
        hook: Hook::decode(&hook.encode().unwrap()).unwrap(),
    };
    let began = Instant::now();
    let reply = f
        .service
        .dispatch(request, began + Duration::from_millis(1800));
    let took = began.elapsed();
    match Reply::decode(&reply.unwrap_or_else(|e| panic!("{e:?} after {took:?}"))).unwrap() {
        Reply::Answer {
            report: Some(report),
            answer: Answer::Context(text),
            ..
        } => {
            vote(f, id, &hook, report, true);
            (Some(text.as_str().unwrap().into()), took)
        }
        _ => (None, took),
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_busy_engine_costs_no_failure_and_tells_no_old_pass() {
    let (f, id) = live_with(|s| {
        s.git = s.root.parent().unwrap().join("git");
        fs::write(&s.git, GIT).unwrap();
        fs::set_permissions(&s.git, fs::Permissions::from_mode(0o700)).unwrap();
    });
    let busy = PathBuf::from(format!("{}.busy", f.settings.git.display()));
    let test = f.settings.root.join("x.test.mjs");
    lifecycle(
        &f,
        Harness::ClaudeCode,
        "main",
        Origin::Start {
            source: Some("startup".into()),
        },
    );
    let start = batch(&f, &id).0.expect("the start message");
    assert!(start.contains("registered at revision"), "{start}");

    // A recorded failure, and an engine that does not answer.
    run(&f, &id, FAIL);
    fs::write(&busy, "").unwrap();
    let (text, took) = batch(&f, &id);
    let text = text.expect("the recorded failure");
    assert!(took < Duration::from_millis(1800), "{took:?}");
    assert!(
        text.contains("PASS -> FAIL") && text.contains("Recorded at revision"),
        "{text}"
    );
    // It counts as told: not again, nor once the engine confirms it.
    assert_eq!(batch(&f, &id).0, None);
    fs::remove_file(&busy).unwrap();
    assert_eq!(batch(&f, &id).0, None);

    // A recorded pass is not told as the fix of a newer edit.
    run(&f, &id, PASS);
    fs::write(&busy, "").unwrap();
    fs::write(&test, format!("{}//", FAIL)).unwrap();
    let (text, took) = batch(&f, &id);
    assert_eq!(text, None);
    assert!(took < Duration::from_millis(1800), "{took:?}");
    fs::remove_file(&busy).unwrap();
    // The confirmed fix is told, once.
    run(&f, &id, PASS);
    let text = batch(&f, &id).0.expect("the fix");
    assert!(text.contains("FAIL -> PASS"), "{text}");
    assert_eq!(batch(&f, &id).0, None);
}
