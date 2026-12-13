//! Double for the trusted private child. Use the actual pair codec, without
//! requiring a daemon allocator build or a particular installed launcher.
use super::*;
use squeal_daemon::socket::{
    Request,
    native::{self, Operation},
};
use squeal_hooks::{Action, Answer, Reply, ReportId};
use std::{
    io::Read,
    os::{fd::AsFd, unix::net::UnixStream},
    time::Duration,
};

pub fn dev(path: &Path, launch: &str) {
    let script = r#"#!/bin/sh
if [ "$1" = private-pair ]; then
    export TEST_PAIR_ANCHOR="$2" TEST_PAIR_TOKEN="$4"
    exec "${0%/*}/pair" --exact pair::respond --ignored
fi
[ "$#" = 2 ] && [ "$1" = serve-inherited ] && [ "$2" = "${0%/*}/main" ] || exit 1
: > "${0%/*}/launched"
"#;
    fs::write(path, format!("{script}{launch}\nexit 1\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).unwrap();
}

fn receive(stream: &mut UnixStream, scratch: &Scratch, token: &str) -> Request {
    let mut len = [0; 4];
    stream.read_exact(&mut len).unwrap();
    let n = u32::from_be_bytes(len) as usize;
    assert!(n <= 256 * 1024);
    let mut packet = vec![0; n];
    stream.read_exact(&mut packet).unwrap();
    native::decode_request(scratch, token, &packet).unwrap().0
}

#[test]
#[ignore = "test double invoked through the fixture's dev script"]
fn respond() {
    let Ok(anchor) = std::env::var("TEST_PAIR_ANCHOR") else {
        return;
    };
    let token = std::env::var("TEST_PAIR_TOKEN").unwrap();
    let scratch = Scratch::open(Path::new(&anchor)).unwrap();
    let mut stream = UnixStream::from(std::io::stdin().as_fd().try_clone_to_owned().unwrap());
    stream.set_nonblocking(false).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    let req = receive(&mut stream, &scratch, &token);
    let base = Path::new(&anchor).parent().unwrap();
    let Request::Native { op, settings, hook } = &req else {
        panic!()
    };
    let held = base.join("suppress").exists();
    let report = ReportId(format!("r{}", "a".repeat(32)));
    let reply = match op {
        Operation::Preflight => {
            fs::write(base.join("preflight"), []).unwrap();
            native::Reply::Prelude {
                eligible: !held,
                stamp: None,
            }
        }
        Operation::Admit { engine: None, .. } => {
            fs::write(base.join("admitted"), []).unwrap();
            native::Reply::Hook {
                route: native::Route::Private,
                reply: if held {
                    assert!(matches!(
                        op,
                        Operation::Admit {
                            prior: native::Prior::Paired,
                            ..
                        }
                    ));
                    let Action::Prepare(p) = &hook.action else {
                        panic!()
                    };
                    Reply::Answer {
                        generation: p.generation.clone(),
                        report: Some(report.clone()),
                        answer: Answer::Context("history".into()),
                    }
                } else {
                    Reply::Miss
                },
            }
        }
        _ => panic!(),
    };
    stream
        .write_all(&native::encode_reply(&token, &req, Ok(reply)).unwrap())
        .unwrap();
    if held && matches!(op, Operation::Admit { .. }) {
        let vote = receive(&mut stream, &scratch, &token);
        let Request::Native {
            op: Operation::PrivateVerdict,
            settings: prior,
            hook: v,
        } = &vote
        else {
            panic!()
        };
        assert!(
            prior == settings
                && v.harness == hook.harness
                && v.session == hook.session
                && v.agent == hook.agent
        );
        assert!(
            v.action
                == Action::Verdict {
                    report: report.clone(),
                    accepted: true
                }
        );
        let reply = native::Reply::Hook {
            route: native::Route::Private,
            reply: Reply::Verdict {
                report,
                accepted: true,
            },
        };
        stream
            .write_all(&native::encode_reply(&token, &vote, Ok(reply)).unwrap())
            .unwrap();
        fs::write(base.join("voted"), []).unwrap();
    }
}

#[test]
fn suppressed_private_open_uses_one_paired_report_and_its_inherited_verdict() {
    let f = Fixture::new();
    f.schema();
    fs::write(f.file.with_file_name("suppress"), []).unwrap();
    let out = f.run("codex", "session-start", event(&f.root, "resume"));
    assert!(out.status.success() && out.stderr.is_empty());
    assert_eq!(
        out.stdout,
        br#"{"hookSpecificOutput":{"hookEventName":"SessionStart","additionalContext":"history"}}"#
    );
    assert!(f.marker("preflight") && f.marker("admitted") && f.marker("voted"));
    assert!(!f.marker("launched") && !f.marker("probed"));
    // The pair is a scripted acknowledgement, not a durable writer.
    assert!(!f.debt("main").unwrap().1);
}
