//! A scripted peer, so even the Node-free Rust matrix covers pipe and process loss.
use super::*;
use crate::MARKER;
use squeal_json::{object, parse};
use squeal_keys::failure::{SourceLocation, describe_runner_failure, failure_text};
use squeal_keys::volatile::TempRoots;
use std::process::Stdio;

const WAIT: Duration = Duration::from_secs(5);
const SHORT: Duration = Duration::from_millis(150);

fn connect(protocol: i64, version: &str, body: &str) -> Result<Client, ClientError> {
    let started = object! {
        "protocol" => protocol, "version" => version,
        "host" => object! {"pid" => 123, "nodeVersion" => "v26", "platform" => "linux", "arch" => "x64"},
        "adapter" => object! {"name" => "node:test", "adapterVersion" => "1", "focuses" => false, "members" => squeal_json::array![]},
        "values" => object! {"omittedTestFiles" => 0, "widths" => Value::Null},
    };
    let script = format!(
        r#"
        recv() {{ IFS= read -r line && [ "$line" = "$marker$1" ] || {{ printf 'unexpected: %s\n' "$line" >&2; exit 1; }}; }}
        send() {{ printf '%s%s\n' "$marker" "$1"; }}
        IFS= read -r start
        printf 'noise\nnoise before marker '
        send '{{"id":1,"r":{started}}}'
        {body}
    "#
    );
    let mut cmd = Command::new("/bin/sh");
    cmd.env_clear()
        .env("marker", MARKER)
        .arg("-c")
        .arg(script)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    Client::connect(
        cmd,
        HostStart {
            runner: HostRunner::NodeTest,
            protocol: RUNNER_HOST_PROTOCOL,
            version: BUNDLE_VERSION.into(),
            options: object! {},
            policy: object! {},
        },
        WAIT,
    )
}

fn peer(script: &str) -> Client {
    connect(RUNNER_HOST_PROTOCOL, BUNDLE_VERSION, script).unwrap()
}

#[test]
fn untrusted_host_identity_until_both_versions_match() {
    for (protocol, version) in [(2, BUNDLE_VERSION), (RUNNER_HOST_PROTOCOL, "0.1.1-other")] {
        assert!(
            matches!(connect(protocol, version, "read -r line"), Err(ClientError::Invalid(reason)) if reason.contains("refused Squeal"))
        );
    }
}

#[test]
fn cancel_and_forced_ack_are_correlated_with_the_open_run() {
    let mut client = peer(
        r#"
        recv '{"m":"policy","a":[{"tierSize":2}]}'
        recv '{"id":2,"m":"run","a":[]}'
        send '{"ev":"beforeForce","run":2,"env":{"test":"yes"}}'
        recv '{"m":"forced","a":[2]}'
        recv '{"id":3,"m":"cancel","a":[2,"signal","edit"]}'
        recv '{"id":4,"m":"cancel","a":[2,"stop"]}'
        send '{"id":4,"r":true}'
        send '{"id":4,"r":false}'
        send '{"id":99,"r":false}'
        send '{"id":3,"r":true}'
        send '{"ev":"fileEnded","run":2,"testFile":{"path":"first"}}'
        send '{"id":2,"r":{"end":"cancelled"}}'
        recv '{"id":5,"m":"testFiles","a":[]}'
        send '{"id":5,"e":{"message":"not now"}}'
        recv '{"id":6,"m":"close","a":[]}'
        send '{"id":6,"r":true}'
    "#,
    );
    client
        .notice(Notice::Policy(object! {"tierSize" => 2}))
        .unwrap();
    let run = client.request(Method::Run, vec![], WAIT).unwrap();
    let id = run.id();
    assert_eq!(
        client.events().recv_timeout(WAIT).unwrap(),
        Event::BeforeForce {
            run: id,
            env: object! {"test" => "yes"}
        }
    );
    client.notice(Notice::Forced(id)).unwrap();
    let cancelled = client
        .cancel(id, Cancel::Signal, Some("edit".into()), WAIT)
        .unwrap();
    let stopped = client.cancel(id, Cancel::Stop, None, WAIT).unwrap();
    assert_eq!(stopped.wait(), Ok(Value::Bool(true)));
    assert_eq!(cancelled.wait(), Ok(Value::Bool(true)));
    assert_eq!(run.wait().unwrap()["end"], "cancelled");
    assert_eq!(
        client.events().recv_timeout(WAIT).unwrap(),
        Event::FileEnded {
            run: id,
            test_file: object! {"path" => "first"}
        }
    );
    assert!(
        matches!(client.request(Method::TestFiles, vec![], WAIT).unwrap().wait(), Err(ClientError::Rejected(e)) if e.message == "not now")
    );
    client.close(WAIT).unwrap();
}

#[test]
fn runner_replies_keep_lone_surrogate_distinct_from_replacement() {
    let roots = TempRoots::new(&["/tmp"]);
    let mut fingerprints = vec![];
    let vectors = include_str!("../../../../../test/contracts/runner-errors/frames.jsonl");
    for line in vectors.lines().take(2) {
        let vector = parse(line).unwrap();
        let frame = vector["frame"].as_str().unwrap().replace('\'', "'\\''");
        let mut client = peer(&format!(
            "recv '{{\"id\":2,\"m\":\"run\",\"a\":[]}}'\nprintf '%s' '{frame}'"
        ));
        let report = client
            .request(Method::Run, vec![], WAIT)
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
fn eof_drains_the_last_reply_and_stderr_without_waiting_for_inherited_pipes() {
    let mut client = peer(
        r#"
        read -r first; read -r second; read -r third
        /bin/sleep 3 &
        send '{"id":2,"r":"last reply"}'
        send '{"id":3,"r":"not a reply"}' >&2
        printf 'not-in-tail%2500sdiagnostic' 'x' >&2
        exit 7
    "#,
    );
    let start = Instant::now();
    let first = client.request(Method::Run, vec![], WAIT).unwrap();
    let second = client.request(Method::TestFiles, vec![], WAIT).unwrap();
    let third = client.request(Method::Environment, vec![], WAIT).unwrap();
    assert_eq!(first.wait().unwrap(), "last reply");
    let loss = second.wait().unwrap_err();
    assert_eq!(third.wait().unwrap_err(), loss);
    assert_eq!(client.lost(), Some(&loss));
    assert_eq!(
        client.request(Method::Run, vec![], WAIT).err(),
        Some(loss.clone())
    );
    assert!(
        matches!(loss, ClientError::Lost { ref reason, timed_out:false, ref stderr } if reason.as_str().unwrap().contains('7') && stderr == "xdiagnostic"),
        "{loss:?}"
    );
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn terminal_error_or_malformed_frame_settles_all_calls() {
    for reply in [r#"{"id":2,"e":{"message":"gone","ends":true}}"#, "not JSON"] {
        let mut client = peer(&format!(
            "read -r a; read -r b; send '{reply}'; read -r tail"
        ));
        let run = client.request(Method::Run, vec![], WAIT).unwrap();
        let cancel = client.cancel(run.id(), Cancel::Stop, None, WAIT).unwrap();
        let loss = run.wait().unwrap_err();
        assert_eq!(cancel.wait().unwrap_err(), loss);
        assert!(matches!(
            loss,
            ClientError::Lost {
                timed_out: false,
                ..
            }
        ));
    }
}

#[test]
fn a_full_input_pipe_does_not_block_deadlines_or_shutdown() {
    let mut client = peer("trap '' TERM; exec /bin/sleep 5");
    let run = client
        .request(Method::Run, vec!["x".repeat(2_000_000).into()], WAIT)
        .unwrap();
    let start = Instant::now();
    let cancel = client
        .cancel(run.id(), Cancel::Signal, None, SHORT)
        .unwrap();
    let loss = cancel.wait().unwrap_err();
    assert_eq!(run.wait().unwrap_err(), loss);
    assert!(matches!(
        loss,
        ClientError::Lost {
            timed_out: true,
            ..
        }
    ));
    drop(client);
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn close_is_bounded_even_after_ack_and_settles_pending() {
    let mut client = peer(
        r#"
        read -r a; read -r b
        trap '' TERM
        send '{"id":3,"r":true}'
        exec /bin/sleep 5
    "#,
    );
    let run = client.request(Method::Run, vec![], WAIT).unwrap();
    let start = Instant::now();
    assert!(matches!(
        client.close(SHORT),
        Err(ClientError::Lost {
            timed_out: true,
            ..
        })
    ));
    assert!(matches!(
        run.wait().unwrap_err(),
        ClientError::Lost {
            timed_out: true,
            ..
        }
    ));
    assert!(start.elapsed() < Duration::from_secs(2));
}

#[test]
fn a_reply_before_a_bad_line_is_final() {
    let mut client = peer(
        r#"
        read -r a; read -r b
        printf '%s{"id":2,"r":1}\n%sbad\n' "$marker" "$marker"
    "#,
    );
    let first = client.request(Method::Run, vec![], WAIT).unwrap();
    let second = client.request(Method::TestFiles, vec![], WAIT).unwrap();
    assert_eq!(first.wait().unwrap(), 1);
    assert!(matches!(second.wait(), Err(ClientError::Lost { .. })));
}

#[test]
fn start_and_drop_do_not_wait_for_an_unresponsive_host() {
    let mut cmd = Command::new("/bin/sh");
    cmd.env_clear()
        .arg("-c")
        .arg("trap '' TERM; exec /bin/sleep 5")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let start = Instant::now();
    let handshake = HostStart {
        protocol: RUNNER_HOST_PROTOCOL,
        version: BUNDLE_VERSION.into(),
        runner: HostRunner::NodeTest,
        options: object! {},
        policy: object! {},
    };
    assert!(matches!(
        Client::connect(cmd, handshake, SHORT),
        Err(ClientError::Lost {
            timed_out: true,
            ..
        })
    ));
    let mut client = peer("trap '' TERM; exec /bin/sleep 5");
    let call = client.request(Method::Run, vec![], WAIT).unwrap();
    drop(client);
    assert_eq!(call.wait(), Err(ClientError::Closed));
    assert!(start.elapsed() < Duration::from_secs(2));
}
