use super::*;
use socket::native::{Operation, Prior, Reply as Envelope, Route as Target, Stamp};
use std::path::Path;

struct Native {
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
    fn connect(&mut self, _: &Call, _: &Entry, _: Instant) -> Result<Option<Binding>, Fault> {
        panic!("second route")
    }
    fn end_session(&mut self, _: &Input, _: &[Location], _: &Entry) -> Result<(), Fault> {
        panic!()
    }
}

fn epoch() -> String {
    format!("h{}", "b".repeat(32))
}

struct Desk(Mutex<Vec<Action>>, fn(usize) -> Reply);
impl Handler for Desk {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        let mut seen = self.0.lock().unwrap();
        let reply = self.1(seen.len());
        match req {
            Request::Native { op, hook, .. } => {
                let route = match &op {
                    Operation::Admit { engine, .. } if seen.is_empty() => engine
                        .clone()
                        .map(Target::Engine)
                        .unwrap_or_else(|| Target::History(epoch())),
                    Operation::Control { epoch: id } if *id == epoch() => Target::History(epoch()),
                    _ => panic!("unplanned operation"),
                };
                seen.push(hook.action.clone());
                Envelope::Hook { route, reply }.encode(&op, &hook)
            }
            Request::Hook {
                registration, hook, ..
            } => {
                assert_eq!(registration, "a".repeat(32));
                seen.push(hook.action);
                Ok(reply.encode()?)
            }
            _ => panic!(),
        }
    }
}

fn native_provider(f: &Fixture, binding: Binding) -> Native {
    let root = Path::new(&f.at.root);
    Native {
        client: Some(native::Client {
            scratch: binding.scratch,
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
            target: native::Target::Ready(binding.owner),
            deadline: f.entry().deadline,
        }),
        engine: None,
        prior: Prior::Expected(Stamp {
            generation: generation(),
            turn: 8,
            leave: None,
        }),
        pin: binding.generation,
    }
}

#[test]
fn first_native_reply_rotates_on_history_and_votes_once_after_wake() {
    let f = Fixture::new();
    let peer = Arc::new(Desk(Mutex::default(), |step| match step {
        0 => pending(1),
        1 => pending(2),
        2 => held(Answer::Wake("alert".into())),
        _ => verdict(true),
    }));
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let (server, fake) = serve(&f, &guard, peer.clone());
    let (mut out, stdout) = pipe().unwrap();
    let (mut err, stderr) = pipe().unwrap();
    let mut provider = native_provider(&f, fake.0);
    let result = f.invoke(&mut provider, &stdout, &stderr);
    server.close().unwrap();
    drop((stdout, stderr));
    let mut bytes = vec![];
    out.read_to_end(&mut bytes).unwrap();
    assert!(bytes.is_empty());
    err.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"alert");
    assert_eq!((result.exit, result.verdict), (2, Some(true)));
    let seen = peer.0.lock().unwrap();
    assert!(matches!(&seen[0], Action::Prepare(p) if p.generation == f.pin));
    assert!(
        seen[1..]
            == [
                Action::Poll(wait(1)),
                Action::Poll(wait(2)),
                Action::Verdict {
                    report: report(),
                    accepted: true
                }
            ]
    );
}
