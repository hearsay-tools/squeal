//! Independent expectations, not JSON extracted from the frames under test.
use squeal_json::{JsString, Value, array, object};
use squeal_wire::{
    Adapter, Event, Host, HostError, HostRunner, HostStart, HostStarted, HostValues, LeftOut,
    LineReader, Member, Message, Method, Notice, RUNNER_HOST_PROTOCOL, RootStat, encode_line,
};

const FRAMES: &str = include_str!("../../../../test/contracts/wire/frames.txt");
const VERSION: &str = "0.1.801";
const SOURCE: &str = "src/a.js";
const BLOB: &str = "e69de29bb2d1d6434b8b29ae775ad8c2e48c5391";

fn file() -> Value {
    object! {"project" => "unit", "path" => "test/🐷.mjs"}
}

fn policy(observe: bool) -> Value {
    object! {
        "observe" => observe, "exclude" => array!["dist/**"], "excludeProjects" => array![],
        "coverage" => true, "coverageChildren" => false, "tierSize" => 2,
    }
}

fn start() -> HostStart {
    let project = object! {
        "name" => "unit", "argv" => array![], "env" => object!{}, "include" => array!["test/*.mjs"],
    };
    HostStart {
        protocol: RUNNER_HOST_PROTOCOL,
        version: VERSION.into(),
        runner: HostRunner::NodeTest,
        options: object! {
            "childEnv" => object!{"SQUEAL_LANE" => "unit"}, "maxWorkers" => 2,
            "process" => object!{
                "project" => project, "tempDir" => "/tmp/unit", "coverage" => true,
            },
        },
        policy: policy(true),
    }
}

fn started() -> HostStarted {
    HostStarted {
        protocol: RUNNER_HOST_PROTOCOL,
        version: VERSION.into(),
        host: Host {
            pid: 123,
            node_version: "v22.19.0".into(),
            platform: "linux".into(),
            arch: "arm64".into(),
        },
        adapter: Adapter {
            name: "node:test".into(),
            adapter_version: "1".into(),
            focuses: false,
            members: vec![Member::Recheck],
        },
        values: HostValues {
            restart_host: false,
            read_as: Default::default(),
            settled: vec![],
            loads: None,
            omitted_test_files: 0,
            left_out: None,
            widths: Value::Null,
        },
        root_stat: Some(RootStat {
            dev: 42.0,
            ino: 90210.0,
        }),
    }
}

fn requests() -> Vec<Message> {
    use Method::*;
    let mut requests = vec![start().request(1)];
    let cases = [
        (
            Invalidate,
            vec![array![object! {"path" => SOURCE, "kind" => "change"}]],
        ),
        (Recheck, vec![]),
        (Affected, vec![array![SOURCE]]),
        (Closure, vec![file()]),
        (Enumerate, vec![file()]),
        (TestFiles, vec![]),
        (GlobalSetups, vec![]),
        (Environment, vec![]),
        (
            Run,
            vec![
                array![file()],
                object! {
                    "runId" => "r1", "logDir" => "/tmp/r1", "timeoutMs" => Value::Null,
                    "beforeForce" => true, "alive" => 2500,
                },
            ],
        ),
        (Cancel, vec![10.into(), "signal".into(), "edit".into()]),
        (Close, vec![]),
        (
            Tree,
            vec![
                array![object! {"path" => SOURCE, "blob" => BLOB, "mode" => "x"}],
                object! {"worktreeId" => "0123456789abcdef", "sole" => true},
            ],
        ),
        (
            Write,
            vec![object! {
                "files" => array![object!{
                    "path" => SOURCE, "blob" => BLOB, "mode" => "x", "size" => 0,
                }],
                "gzip" => "H4sIAAAAAAAAAwMAAAAAAAAAAAA=", "removed" => array!["old"],
            }],
        ),
        (Blobs, vec![array![SOURCE]]),
        (Install, vec![]),
        (Setup, vec!["scripts/setup.sh".into()]),
        (CoreEnvironment, vec![array!["LANG", "CI"]]),
        (
            Admit,
            vec![object! {"want" => 2, "least" => 1, "token" => "r1", "kind" => "checkpoint"}],
        ),
        (MarkDirty, vec![]),
        (SweepDirty, vec![]),
        (EnvPath, vec![]),
    ];
    for (method, args) in cases {
        requests.push(Message::Request {
            id: requests.len() as i64 + 1,
            method,
            args,
        });
    }
    assert_eq!(requests.len(), 22);
    requests
}

fn messages() -> Vec<Message> {
    let mut messages = requests();
    let lone = JsString::from_utf16(vec![0xd800]);
    let mut error = JsString::from("load ");
    error.push_js(&lone);
    error.push_str(": missing");
    let report = object! {
        "end" => "completed", "durationMs" => 0.0000015, "completedFiles" => array![file()],
        "results" => array![], "fileErrors" => array![], "failure" => Value::Null,
    };
    messages.extend([
        Message::Notice(Notice::Policy(policy(false))),
        Message::Notice(Notice::Forced(10)),
        Message::Reply {
            id: 1,
            result: Ok(started().into()),
        },
        Message::Reply {
            id: 10,
            result: Ok(report),
        },
        Message::Reply {
            id: 14,
            result: Ok(Value::Null),
        },
        Message::Reply {
            id: 5,
            result: Err(HostError {
                message: error,
                ends: false,
            }),
        },
        Message::Reply {
            id: 13,
            result: Err(HostError {
                message: "tree taken".into(),
                ends: true,
            }),
        },
    ]);
    let mut text = JsString::from("a\nb 🐷 \u{1}squeal-runner-host ");
    text.push_js(&JsString::from_utf16(vec![0xdfff]));
    let coverage = object! {
        "runId" => "r1",
        "sources" => array![object!{"path" => SOURCE, "code" => "x", "map" => Value::Null}],
        "tables" => array![array![array!["/w/src/a.js", 0]]],
        "files" => array![object!{
            "testFile" => file(), "payload" => "/tmp/p.json", "table" => 0,
        }],
    };
    let events = [
        Event::Note {
            text,
            topic: Some("setup".into()),
        },
        Event::Optimizer(vec!["unit".into()]),
        Event::Values(HostValues {
            restart_host: true,
            read_as: [("a".into(), Some("b1".into())), ("no".into(), None)].into(),
            settled: vec!["a".into()],
            loads: Some(object! {
                "config" => "c1",
                "files" => object! {
                    "/w/a" => object! { "left" => object! { "bytes" => "b2" }, "times" => 2 },
                },
            }),
            omitted_test_files: 2,
            left_out: Some(LeftOut {
                excluded: 1,
                typecheck: 1,
            }),
            widths: object! {"z" => 1, "a" => 2},
        }),
        Event::FileEnded {
            run: 10,
            test_file: file(),
        },
        Event::BeforeForce {
            run: 10,
            env: object! {"Z" => "z", "10" => 10, "2" => 2, "A" => lone},
        },
        Event::Coverage(coverage),
        Event::Alive(10),
    ];
    messages.extend(events.map(Message::Event));
    messages
}

#[test]
fn writes_typescript_bytes() {
    let mut lines = String::new();
    for message in messages() {
        lines.push_str(&encode_line(message).unwrap());
    }
    assert_eq!(lines, FRAMES);
}

#[test]
fn reads_typescript_bytes_and_projects_start_metadata() {
    let decoded = LineReader::default().push(FRAMES.as_bytes()).unwrap();
    assert_eq!(decoded, messages());
    let Message::Request { args, .. } = &decoded[0] else {
        panic!()
    };
    assert_eq!(HostStart::try_from(&args[0]).unwrap(), start());
    let Message::Reply {
        result: Ok(reply), ..
    } = &decoded[24]
    else {
        panic!()
    };
    assert_eq!(HostStarted::try_from(reply).unwrap(), started());
}

#[test]
fn start_reply_keeps_optional_identity_and_does_not_invent_peer_values() {
    let mut peer = started();
    peer.root_stat = None;
    peer.adapter.members.push(Member::GlobalSetups);
    peer.protocol = 2;
    peer.version = "other".into();
    let value = Value::from(peer.clone());
    assert!(value.get("rootStat").is_none());
    assert_eq!(HostStarted::try_from(&value).unwrap(), peer);

    peer.root_stat = Some(RootStat {
        dev: 1.0,
        ino: 1e19,
    });
    let Value::Object(mut raw) = Value::from(peer.clone()) else {
        panic!()
    };
    assert_eq!(
        HostStarted::try_from(&Value::Object(raw.clone())).unwrap(),
        peer
    );
    raw.insert(
        "host",
        object! {"pid" => 42, "platform" => "linux", "arch" => "arm64"},
    );
    assert!(HostStarted::try_from(&Value::Object(raw)).is_err());
}

/// 032-583. Only a file that a reason explains leaves the listing whole.
#[test]
fn omitted_files_are_told_apart_by_reason() {
    let left = |omitted_test_files, reasons: Option<(i64, i64)>| {
        HostValues {
            restart_host: false,
            read_as: Default::default(),
            settled: vec![],
            loads: None,
            omitted_test_files,
            left_out: reasons.map(|(excluded, typecheck)| LeftOut {
                excluded,
                typecheck,
            }),
            widths: Value::Null,
        }
        .left_out()
    };
    assert_eq!(left(0, None), Some(0));
    assert_eq!(left(0, Some((0, 0))), Some(0));
    assert_eq!(left(3, Some((1, 2))), Some(3));
    for (omitted, reasons) in [
        (1, None),
        (-1, None),
        (3, Some((1, 1))),
        (1, Some((1, 1))),
        (1, Some((2, -1))),
        (i64::MIN, Some((i64::MAX, 1))),
    ] {
        assert_eq!(left(omitted, reasons), None, "{omitted} {reasons:?}");
    }
}
