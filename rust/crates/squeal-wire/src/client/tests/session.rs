use super::{WAIT, peer};
use crate::runner::Session;
use crate::{Cancel, ClientError, Event};

use squeal_json::{Value, object, parse};
use squeal_keys::failure::{SourceLocation, describe_runner_failure, failure_text};
use squeal_keys::volatile::TempRoots;
use squeal_store::repos::TestFileRef;
use std::time::{Duration, Instant};

#[test]
fn cancel_and_forced_ack_are_correlated_with_the_open_run() {
    let mut client = Session::from(peer(
        r#"
        recv '{"m":"policy","a":[{"tierSize":2}]}'
        recv '{"id":2,"m":"run","a":[[{"project":"p","path":"first"}],{"runId":"run","logDir":"/logs","timeoutMs":null,"beforeForce":true}]}'
        send '{"ev":"beforeForce","run":2,"env":{"test":"yes"}}'
        recv '{"m":"forced","a":[2]}'
        recv '{"id":3,"m":"cancel","a":[2,"signal","edit"]}'
        recv '{"id":4,"m":"cancel","a":[2,"stop"]}'
        send '{"id":4,"r":true}'
        send '{"id":4,"r":false}'
        send '{"id":99,"r":false}'
        send '{"id":3,"r":true}'
        send '{"ev":"fileEnded","run":2,"testFile":{"project":"p","path":"first"}}'
        send '{"ev":"values","values":{"omittedTestFiles":5,"widths":null}}'
        send '{"id":2,"r":{"end":"completed","durationMs":2,"results":[],"fileErrors":[],"failure":null,"completedFiles":[{"project":"p","path":"first"}]}}'
        recv '{"id":5,"m":"testFiles","a":[]}'
        send '{"id":5,"e":{"message":"not now"}}'
        recv '{"id":6,"m":"close","a":[]}'
        send '{"id":6,"r":true}'
    "#,
    ));
    client.policy(object! {"tierSize" => 2}).unwrap();
    let file = TestFileRef::new("p", "first");
    let options = object! {"runId" => "run", "logDir" => "/logs", "timeoutMs" => Value::Null, "beforeForce" => true};
    let mut run = client
        .run(std::slice::from_ref(&file), options, WAIT)
        .unwrap();
    let id = run.id();
    assert_eq!(
        client.event_timeout(WAIT).unwrap(),
        Event::BeforeForce {
            run: id,
            env: object! {"test" => "yes"}
        }
    );
    assert!(run.try_take().is_none());
    client.forced(id).unwrap();
    let cancelled = client
        .cancel(id, Cancel::Signal, Some("edit".into()), WAIT)
        .unwrap();
    let stopped = client.cancel(id, Cancel::Stop, None, WAIT).unwrap();
    assert_eq!(stopped.wait(), Ok(true));
    assert_eq!(cancelled.wait(), Ok(true));
    let bound = Instant::now() + WAIT;
    let report = loop {
        if let Some(result) = run.try_take() {
            break result.unwrap();
        }
        assert!(Instant::now() < bound);
        std::thread::sleep(Duration::from_millis(1));
    };
    assert!(run.try_take().is_none());
    assert_eq!(report["completedFiles"][0], file.json());
    assert_eq!(
        client.event_timeout(WAIT).unwrap(),
        Event::FileEnded {
            run: id,
            test_file: file.json()
        }
    );
    assert_eq!(
        client.try_event(),
        Some(Event::Values(client.values().clone()))
    );
    assert_eq!(client.values().omitted_test_files, 5);
    assert!(
        matches!(client.test_files(WAIT).unwrap().wait(), Err(ClientError::Rejected(e)) if e.message == "not now")
    );
    client.close(WAIT).unwrap();
}

#[test]
fn runner_replies_keep_lone_surrogate_distinct_from_replacement() {
    let roots = TempRoots::new(&["/tmp"]);
    let mut fingerprints = vec![];
    let vectors = include_str!("../../../../../../test/contracts/runner-errors/frames.jsonl");
    for line in vectors.lines().take(2) {
        let vector = parse(line).unwrap();
        let frame = vector["frame"].as_str().unwrap().replace('\'', "'\\''");
        let mut client = Session::from(peer(&format!(
            "recv '{{\"id\":2,\"m\":\"run\",\"a\":[[{{\"project\":\"\",\"path\":\"a.test.js\"}}],{{\"runId\":\"r\",\"logDir\":\"/logs\",\"timeoutMs\":5}}]}}'\nprintf '%s' '{frame}'"
        )));
        let report = client
            .run(
                &[TestFileRef::new("", "a.test.js")],
                object! {"runId" => "r", "logDir" => "/logs", "timeoutMs" => 5},
                WAIT,
            )
            .unwrap()
            .wait()
            .unwrap();
        let result = &report["results"][0];
        let errors = result["errors"].as_array().unwrap();
        let location = SourceLocation::from_json(&result["location"]);
        let fresh = describe_runner_failure(&roots, errors, location.as_ref());
        assert_eq!(vector["summary"], Value::from(&fresh.summary));
        assert_eq!(vector["fingerprint"], Value::from(&fresh.fingerprint));
        let stored = failure_text(Some(&fresh.summary), errors).unwrap();
        assert_eq!(vector["id"], stored.id.as_str());
        fingerprints.push(fresh.fingerprint);
    }
    assert_ne!(fingerprints[0], fingerprints[1]);
}

#[test]
fn a_consumer_that_stops_draining_loses_the_host_not_the_evidence() {
    let mut session = Session::from(peer(
        r#"
        read -r call
        i=0
        while [ "$i" -lt 1025 ]; do send '{"ev":"note","text":"event"}'; i=$((i+1)); done
        send '{"id":2,"r":[]}'
    "#,
    ));
    let loss = session.test_files(WAIT).unwrap().wait().unwrap_err();
    assert!(matches!(
        loss,
        ClientError::Lost {
            timed_out: false,
            ..
        }
    ));
    assert_eq!(session.lost(), Some(&loss));
    assert_eq!(std::iter::from_fn(|| session.try_event()).count(), 1024);
}

#[test]
fn closure_checks_identity_keeps_utf16_and_never_guesses_packages_or_imports() {
    let mut session = Session::from(peer(
        r#"
        read -r call
        send '{"id":2,"r":{"testFile":{"path":"a","project":"p"},"paths":[]}}'
        read -r call
        send '{"id":3,"r":{"testFile":{"path":"a","project":"p"},"paths":[],"imports":[],"packages":{"imports":[],"builtins":[]}}}'
        read -r call
        send '{"id":4,"r":{"testFile":{"path":"a","project":"p"},"paths":["z","a"],"packages":{"imports":[{"from":"","name":"\ud800","manifest":true}],"builtins":["module"]},"globs":[{"path":"a","directories":["d"],"recursive":["d"]}]}}'
        read -r call
        send '{"id":5,"r":{"testFile":{"path":"a","project":"p"},"paths":[],"packages":null}}'
        read -r call
        send '{"id":6,"r":{"testFile":{"path":"a","project":"other"},"paths":[]}}'
        read -r call
        send '{"id":7,"r":{"testFile":{"path":"a","project":"p"},"paths":["\ud800"]}}'
        read -r call
        send '{"id":8,"r":true}'
    "#,
    ));
    let file = TestFileRef::new("p", "a");
    let mut closure = || session.closure(&file, WAIT).unwrap().wait();
    let absent = closure().unwrap();
    assert!(absent.packages.is_none() && absent.imports.is_none());
    let empty = closure().unwrap();
    assert!(empty.packages.unwrap().imports.is_empty());
    assert!(empty.imports.unwrap().is_empty());
    let full = closure().unwrap();
    assert_eq!(full.paths, ["z".into(), "a".into()]);
    let packages = full.packages.unwrap();
    assert_eq!(packages.builtins, ["module"]);
    assert_eq!(
        packages.imports[0].name.units().collect::<Vec<_>>(),
        [0xd800]
    );
    assert!(packages.imports[0].manifest);
    assert_eq!(full.globs.unwrap()[0].recursive, ["d"]);
    for _ in 0..3 {
        assert!(matches!(closure(), Err(ClientError::Invalid(_))));
    }
    session.close(WAIT).unwrap();
}

#[test]
fn edits_submit_with_a_run_open_and_its_deadline_loses_both() {
    use crate::runner::{Change, InvalidatedPath};
    let mut session = Session::from(peer(
        r#"
        read -r run
        recv '{"id":3,"m":"invalidate","a":[[{"path":"a","kind":"touch","named":true}]]}'
        send '{"ev":"alive","run":2}'
        read -r more
    "#,
    ));
    let options = object! {"runId" => "r", "logDir" => "/logs", "timeoutMs" => Value::Null};
    let run = session
        .run(&[TestFileRef::new("p", "a")], options, super::SHORT)
        .unwrap();
    let edit = session
        .invalidate(
            &[InvalidatedPath {
                path: "a".into(),
                kind: Change::NamedTouch,
            }],
            WAIT,
        )
        .unwrap();
    assert_eq!(session.event_timeout(WAIT).unwrap(), Event::Alive(run.id()));
    let loss = edit.wait().unwrap_err();
    assert!(matches!(
        loss,
        ClientError::Lost {
            timed_out: true,
            ..
        }
    ));
    assert_eq!(run.wait(), Err(loss.clone()));
    assert_eq!(session.lost(), Some(&loss));
}

#[test]
fn stop_sends_both_controllers_but_step_down_only_signals_and_checks_delivery() {
    use crate::runner::CancelCause;
    let mut client = Session::from(peer(
        r#"
        recv '{"id":2,"m":"cancel","a":[41,"stop"]}'
        recv '{"id":3,"m":"cancel","a":[41,"signal","stop"]}'
        send '{"id":3,"r":true}'
        send '{"id":2,"r":false}'
        recv '{"id":4,"m":"cancel","a":[42,"signal","step-down"]}'
        send '{"id":4,"r":true}'
        recv '{"id":5,"m":"cancel","a":[43,"stop"]}'
        recv '{"id":6,"m":"cancel","a":[43,"signal","stop"]}'
        send '{"id":5,"r":true}'
        send '{"id":6,"r":false}'
        recv '{"id":7,"m":"close","a":[]}'
        send '{"id":7,"r":true}'
    "#,
    ));
    for (id, cause, found) in [
        (41, CancelCause::Stop, false),
        (42, CancelCause::StepDown, true),
        (43, CancelCause::Stop, false),
    ] {
        let mut delivery = client.cancel_with(id, cause, WAIT).unwrap();
        let bound = Instant::now() + WAIT;
        loop {
            if let Some(result) = delivery.try_take() {
                assert_eq!(result, Ok(found));
                break;
            }
            assert!(Instant::now() < bound);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    client.close(WAIT).unwrap();
}

#[test]
fn scheduler_cuts_only_signal_with_their_own_reason() {
    use crate::runner::CancelCause;
    let mut client = Session::from(peer(
        r#"
        recv '{"id":2,"m":"cancel","a":[44,"signal","backlog"]}'
        send '{"id":2,"r":true}'
        recv '{"id":3,"m":"cancel","a":[45,"signal","supersession"]}'
        send '{"id":3,"r":false}'
        recv '{"id":4,"m":"close","a":[]}'
        send '{"id":4,"r":true}'
    "#,
    ));
    for (id, cause, found) in [
        (44, CancelCause::Backlog, true),
        (45, CancelCause::Supersession, false),
    ] {
        let mut delivery = client.cancel_with(id, cause, WAIT).unwrap();
        let bound = Instant::now() + WAIT;
        loop {
            if let Some(result) = delivery.try_take() {
                assert_eq!(result, Ok(found));
                break;
            }
            assert!(Instant::now() < bound);
            std::thread::sleep(Duration::from_millis(1));
        }
    }
    client.close(WAIT).unwrap();
}

#[test]
fn a_missing_signal_ack_is_bounded_and_does_not_replace_a_terminal_report() {
    let mut client = Session::from(peer(
        r#"
        read -r run
        recv '{"id":3,"m":"cancel","a":[2,"stop"]}'
        recv '{"id":4,"m":"cancel","a":[2,"signal","stop"]}'
        send '{"id":2,"r":{"end":"crashed","durationMs":2,"results":[],"fileErrors":[],"failure":"lost worker","completedFiles":[]}}'
        send '{"id":3,"r":true}'
        read -r tail
    "#,
    ));
    let options = object! {"runId"=>"r", "logDir"=>"/logs", "timeoutMs"=>Value::Null};
    let call = client
        .run(&[TestFileRef::new("p", "file")], options, WAIT)
        .unwrap();
    let mut delivery = client
        .cancel_with(call.id(), crate::runner::CancelCause::Stop, super::SHORT)
        .unwrap();
    let bound = Instant::now() + WAIT;
    loop {
        if let Some(result) = delivery.try_take() {
            assert!(matches!(
                result,
                Err(ClientError::Lost {
                    timed_out: true,
                    ..
                })
            ));
            break;
        }
        assert!(Instant::now() < bound);
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(call.wait().unwrap()["end"], "crashed");
}
