use super::*;
use socket::native::{Operation, Prior, Reply as Envelope, Route as Target, Stamp};
use std::{path::Path, sync::atomic::Ordering};

#[path = "private.rs"]
mod private;

pub(super) struct Native {
    client: Option<native::Client>,
    engine: Option<String>,
    prior: Prior,
    pin: Option<Generation>,
}

impl Provider for Native {
    fn prepare(&mut self, request: Admission<'_>) -> Result<Option<Prepared>, Fault> {
        let client = self.client.take().unwrap();
        assert!(request.by() <= request.entry().deadline);
        assert!(request.hook().harness == request.call().harness);
        request
            .admit(
                client,
                self.engine.take(),
                self.prior.clone(),
                self.pin.take(),
                false,
            )
            .map(Some)
    }
    fn end_session(&mut self, _: &Input, _: &[Location], _: &Entry) -> Result<(), Fault> {
        panic!()
    }
}

pub(super) fn engine(f: &Fixture, owner: socket::Pong) -> Native {
    let mut provider = native_provider(f, native::Target::Ready(owner));
    provider.engine = Some("a".repeat(32));
    if f.name == "pre-tool-use" {
        provider.pin = None;
    }
    if f.input == CHILD_STOP
        && let Prior::Expected(stamp) = &mut provider.prior
    {
        stamp.leave = Some(socket::native::Leave {
            at: 1,
            nonce: "d".repeat(32),
        });
    }
    provider
}

fn epoch() -> String {
    format!("h{}", "b".repeat(32))
}

struct Desk<F>(Mutex<Vec<Action>>, F, bool);
impl<F: Fn(usize) -> Reply + Send + Sync + 'static> Handler for Desk<F> {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        let mut seen = self.0.lock().unwrap();
        let reply = self.1(seen.len());
        match req {
            Request::Native { op, hook, .. } => {
                let route = match &op {
                    Operation::Admit { engine, .. } if seen.is_empty() => {
                        assert_eq!(engine.is_some(), self.2);
                        engine
                            .clone()
                            .map(Target::Engine)
                            .unwrap_or_else(|| Target::History(epoch()))
                    }
                    Operation::Control { epoch: id } if !self.2 && *id == epoch() => {
                        Target::History(epoch())
                    }
                    _ => panic!("unplanned operation"),
                };
                seen.push(hook.action.clone());
                Envelope::Hook { route, reply }.encode(&op, &hook)
            }
            Request::Hook {
                registration, hook, ..
            } => {
                assert!(self.2 && !seen.is_empty());
                assert_eq!(registration, "a".repeat(32));
                seen.push(hook.action);
                Ok(reply.encode()?)
            }
            _ => panic!(),
        }
    }
}

pub(super) fn native_provider(f: &Fixture, target: native::Target) -> Native {
    let root = Path::new(&f.at.root);
    Native {
        client: Some(native::Client {
            scratch: f.scratch.clone(),
            settings: socket::Settings {
                root: root.into(),
                home: root.join("home"),
                git: root.join("git"),
                node: root.join("node"),
                bundle: root.join("bundle"),
                env: Default::default(),
            },
            anchor: root.into(),
            dev: root.join("dev"),
            target,
            deadline: f.entry().deadline,
        }),
        engine: None,
        prior: Prior::Expected(Stamp {
            generation: generation(),
            turn: 8,
            leave: None,
        }),
        pin: f.pin.clone(),
    }
}

fn scripted(
    f: &Fixture,
    engine: bool,
    setup: impl FnOnce(&mut Native),
    reply: impl Fn(usize) -> Reply + Send + Sync + 'static,
) -> (Outcome, Vec<Action>, Vec<u8>) {
    let peer = Arc::new(Desk(Mutex::default(), reply, engine));
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let (server, owner) = listen(f, &guard, peer.clone());
    let (mut out, stdout) = pipe().unwrap();
    let (mut err, stderr) = pipe().unwrap();
    let mut provider = native_provider(f, native::Target::Ready(owner));
    provider.engine = engine.then(|| "a".repeat(32));
    setup(&mut provider);
    let result = f.invoke(&mut provider, &stdout, &stderr);
    server.close().unwrap();
    drop((stdout, stderr));
    let mut bytes = vec![];
    out.read_to_end(&mut bytes).unwrap();
    assert!(bytes.is_empty());
    err.read_to_end(&mut bytes).unwrap();
    let actions = peer.0.lock().unwrap().clone();
    (result, actions, bytes)
}

fn voted(accepted: bool) -> Action {
    Action::Verdict {
        report: report(),
        accepted,
    }
}

#[test]
fn first_native_reply_rotates_on_history_and_votes_once_after_wake() {
    let f = Fixture::new();
    let (result, seen, bytes) = scripted(
        &f,
        false,
        |_| {},
        |step| match step {
            0 => pending(1),
            1 => pending(2),
            2 => held(Answer::Wake("alert".into())),
            _ => verdict(true),
        },
    );
    assert_eq!(bytes, b"alert");
    assert_eq!((result.exit, result.verdict), (2, Some(true)));
    assert!(matches!(&seen[0], Action::Prepare(p) if p.generation == f.pin && p.started_ms == 123));
    assert!(seen[1..] == [Action::Poll(wait(1)), Action::Poll(wait(2)), voted(true)]);
}

#[test]
fn codex_suppressed_child_news_votes_only_on_the_marked_engine() {
    let mut f = Fixture::new();
    f.options.harness = Harness::Codex;
    f.name = "subagent-stop";
    f.input = CHILD_STOP;
    f.pin = None;
    let (out, seen, bytes) = scripted(
        &f,
        true,
        |provider| {
            let Prior::Expected(stamp) = &mut provider.prior else {
                panic!()
            };
            stamp.leave = Some(socket::native::Leave {
                at: 1,
                nonce: "d".repeat(32),
            });
        },
        |step| match step {
            0 => pending(1),
            1 => held(Answer::Silent),
            _ => verdict(true),
        },
    );
    assert!(bytes.is_empty());
    assert_eq!(
        (out.decision, out.verdict, out.exit),
        (Decision::Silent, Some(true), 0)
    );
    assert!(matches!(&seen[0], Action::Prepare(p) if p.generation == Some(generation())));
    assert!(seen[1..] == [Action::Poll(wait(1)), voted(true)]);
}

#[test]
fn wrong_family_after_poll_or_wrong_paired_generation_never_gets_a_vote() {
    if crate::isolate_handoff() {
        return;
    }
    let mut f = Fixture::new();
    let (out, seen, bytes) = scripted(
        &f,
        true,
        |_| {},
        |step| match step {
            0 => pending(1),
            _ => held(Answer::Block("wrong".into())),
        },
    );
    assert!(bytes.is_empty() && seen[1..] == [Action::Poll(wait(1))]);
    assert_eq!((out.decision, out.verdict), (Decision::Miss, None));

    f.name = "session-start";
    let (out, seen, bytes) = scripted(
        &f,
        false,
        |p| p.prior = Prior::Paired,
        |_| Reply::Answer {
            generation: Some(Generation(format!("g{}", "4".repeat(32)))),
            report: Some(report()),
            answer: Answer::Context("successor".into()),
        },
    );
    assert!(bytes.is_empty() && seen.len() == 1);
    assert!(matches!(&seen[0], Action::Prepare(p) if p.generation == f.pin));
    assert_eq!((out.decision, out.verdict), (Decision::Miss, None));
}

#[test]
fn loss_or_cancellation_after_rotation_cancels_only_the_last_wait() {
    for cancel in [false, true] {
        let f = Fixture::new();
        let flag = f.cancelled.clone();
        let (out, seen, bytes) = scripted(
            &f,
            false,
            |_| {},
            move |step| match step {
                0 => pending(1),
                1 => {
                    flag.store(cancel, Ordering::Release);
                    pending(2)
                }
                2 if !cancel => Reply::Miss,
                _ => Reply::Cancelled(wait(2)),
            },
        );
        assert_eq!((out.decision, out.verdict), (Decision::Miss, None));
        let mut expected = vec![Action::Poll(wait(1))];
        if !cancel {
            expected.push(Action::Poll(wait(2)));
        }
        expected.push(Action::Cancel(wait(2)));
        assert!(bytes.is_empty() && seen[1..] == expected);
    }
}

#[test]
fn reject_another_clone_or_different_literal_root_before_admission() {
    for clone in [false, true] {
        let mut f = Fixture::new();
        if clone {
            f.at.common_dir.push_str("/other");
        }
        let (out, seen, _) = scripted(
            &f,
            false,
            |p| {
                if !clone {
                    p.client.as_mut().unwrap().settings.root.push(".");
                }
            },
            |_| panic!("retargeted"),
        );
        assert!(seen.is_empty());
        assert_eq!(out.decision, Decision::Miss);
    }
}

/// Refuses a Poll, its Cancel, then the vote, around one resumed admission.
struct Refusing(Mutex<Vec<Action>>);
impl Handler for Refusing {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        let mut seen = self.0.lock().unwrap();
        let step = seen.len();
        match req {
            Request::Native { op, hook, .. } => {
                seen.push(hook.action.clone());
                let route = Target::Engine("a".repeat(32));
                let reply = pending(if step == 0 { 1 } else { 2 });
                Envelope::Hook { route, reply }.encode(&op, &hook)
            }
            Request::Hook { hook, .. } => {
                seen.push(hook.action);
                match step {
                    4 => Ok(held(Answer::Wake("alert".into())).encode()?),
                    _ => Err(socket::Refusal::Busy),
                }
            }
            _ => panic!(),
        }
    }
}

struct Resuming(Native, Vec<Native>);
impl Provider for Resuming {
    fn prepare(&mut self, request: Admission<'_>) -> Result<Option<Prepared>, Fault> {
        self.0.prepare(request)
    }
    fn resume(&mut self, request: Admission<'_>) -> Result<Option<Prepared>, Fault> {
        self.1.pop().expect("one resume").prepare(request)
    }
    fn end_session(&mut self, _: &Input, _: &[Location], _: &Entry) -> Result<(), Fault> {
        panic!()
    }
}

/// 032-398: a loss before the Answer resumes the original request. After it,
/// a refused vote stays unknown: no second admission and no second output.
#[test]
fn a_refused_poll_resumes_the_same_wait_but_a_refused_vote_never_does() {
    let f = Fixture::new();
    let peer = Arc::new(Refusing(Mutex::default()));
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let (server, owner) = listen(&f, &guard, peer.clone());
    let (_out, stdout) = pipe().unwrap();
    let (mut err, stderr) = pipe().unwrap();
    let mut provider = Resuming(engine(&f, owner.clone()), vec![engine(&f, owner)]);
    let result = f.invoke(&mut provider, &stdout, &stderr);
    server.close().unwrap();
    drop(stderr);
    let mut bytes = vec![];
    err.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"alert");
    assert_eq!((result.exit, result.verdict), (2, None));
    assert!(provider.1.is_empty());
    let seen = peer.0.lock().unwrap();
    assert!(matches!(&seen[0], Action::Prepare(p) if p.started_ms == 123));
    assert!(seen[3] == seen[0]);
    assert!(seen[1..3] == [Action::Poll(wait(1)), Action::Cancel(wait(1))]);
    assert!(seen[4..] == [Action::Poll(wait(2)), voted(true)]);
}
