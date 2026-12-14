use squeal_daemon::{
    invocation::*,
    launch::ServerGuard,
    scratch::Scratch,
    socket::{self, Handler, Request, Server},
};
use squeal_hooks::{
    Action, Answer, Generation, Harness, Process, Reply, ReportId, WaitId,
    shell::{Fault, Input, Location, Options, Roots},
};
use squeal_json::JsString;
use std::{
    fs,
    io::{Read, Write, pipe},
    os::unix::fs::PermissionsExt,
    process::Command,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::{Duration, Instant},
};

#[path = "invocation/deadlines.rs"]
mod deadlines;
#[path = "invocation/join.rs"]
mod join;
#[path = "invocation/receipts.rs"]
mod receipts;

fn generation() -> Generation {
    Generation(format!("g{}", "1".repeat(32)))
}
fn report() -> ReportId {
    ReportId(format!("r{}", "2".repeat(32)))
}
fn wait(n: u32) -> WaitId {
    WaitId(format!("w{n:032x}"))
}
fn pending(n: u32) -> Reply {
    Reply::Pending {
        wait: wait(n),
        retry_ms: 1,
    }
}
fn held(answer: Answer) -> Reply {
    Reply::Answer {
        generation: Some(generation()),
        report: Some(report()),
        answer,
    }
}

#[test]
fn waiter_rotates_polls_and_votes_once_after_stderr() {
    let (mut out, stdout) = pipe().unwrap();
    let (mut err, stderr) = pipe().unwrap();
    let fixture = Fixture::new();
    let peer = Arc::new(Peer(Mutex::new(vec![]), |step| match step {
        0 => pending(1),
        1 => pending(2),
        2 => held(Answer::Wake("wake!".into())),
        _ => verdict(true),
    }));
    let result = fixture.run(peer.clone(), &stdout, &stderr);
    assert_eq!(result.exit, 2);
    assert_eq!(result.verdict, Some(true));
    drop((stdout, stderr));
    let mut bytes = Vec::new();
    out.read_to_end(&mut bytes).unwrap();
    assert!(bytes.is_empty());
    err.read_to_end(&mut bytes).unwrap();
    assert_eq!(bytes, b"wake!");
    let actions = peer.0.lock().unwrap();
    let Action::Prepare(p) = &actions[0] else {
        panic!()
    };
    assert!(p.generation == Some(generation()));
    assert_eq!(p.started_ms, 123);
    assert!(p.process == Some(Process::Pid(42)));
    assert!(
        actions[1..]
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

#[test]
fn no_entry_base_leaves_relative_before_a_recognition_miss() {
    let mut f = Fixture::new();
    f.name = "pre-tool-use";
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let peer = Arc::new(Peer(Mutex::default(), |_| Reply::Miss));
    let (server, mut provider) = serve(&f, &guard, peer.clone());
    let (input, mut writer) = pipe().unwrap();
    let body = concat!(
        r#"{"session_id":"s","#,
        r#""hook_event_name":"PreToolUse","#,
        r#""cwd":".","#,
        "\n                    ",
        r#""tool_name":"Bash","#,
        r#""tool_input":{"command":"node --test"}}"#,
    );
    writer.write_all(body.as_bytes()).unwrap();
    drop(writer);
    let (_reader, output) = pipe().unwrap();
    let result = run(
        &f.entry(),
        Streams::new(&input, &output, &output),
        &mut Route(f.at.clone()),
        &mut provider,
        |_| true,
    );
    server.close().unwrap();
    assert_eq!(result.decision, Decision::Miss);
    let actions = peer.0.lock().unwrap();
    let [Action::Prepare(p)] = actions.as_slice() else {
        panic!()
    };
    assert!(matches!(&p.event, squeal_hooks::Event::Before { cwd, .. } if cwd == "."));
}

struct Peer<F>(Mutex<Vec<Action>>, F);
impl<F: Fn(usize) -> Reply + Send + Sync + 'static> Handler for Peer<F> {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        engine_reply(req, |registration, hook| {
            assert_eq!(registration, "a".repeat(32));
            assert!(hook.session == "s" && hook.agent == "main");
            let step = {
                let mut actions = self.0.lock().unwrap();
                actions.push(hook.action);
                actions.len() - 1
            };
            Ok((self.1)(step))
        })
    }
}

struct Fixture {
    _dir: tempfile::TempDir,
    scratch: Scratch,
    at: Location,
    options: Options,
    cancelled: Arc<AtomicBool>,
    name: &'static str,
    input: &'static str,
    pin: Option<Generation>,
    budget: Duration,
}

impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().canonicalize().unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            Command::new("sh")
                .args(["-c", "umask 077; exec git init -q"])
                .env_clear()
                .env("PATH", std::env::var_os("PATH").unwrap())
                .current_dir(&path)
                .status()
                .unwrap()
                .success()
        );
        let scratch = Scratch::initialize(&path).unwrap();
        let at = Location {
            root: path.to_str().unwrap().into(),
            common_dir: path.join(".git").to_str().unwrap().into(),
        };
        let mut options = Options::new(Harness::ClaudeCode, "squeal".into(), |_| None);
        options.interactive = true;
        Self {
            _dir: dir,
            scratch,
            at,
            options,
            cancelled: Arc::default(),
            name: "waiter",
            input: INPUT,
            pin: Some(generation()),
            budget: Duration::from_secs(5),
        }
    }
    fn entry(&self) -> Entry<'_> {
        Entry {
            name: self.name,
            options: &self.options,
            process: Some(Process::Pid(42)),
            started_ms: 123,
            deadline: Instant::now() + self.budget,
            cancelled: &self.cancelled,
        }
    }
    fn quiet(&self, peer: Arc<impl Handler>) -> Outcome {
        let (mut reader, writer) = pipe().unwrap();
        let result = self.run(peer, &writer, &writer);
        drop(writer);
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).unwrap();
        assert!(bytes.is_empty());
        assert_eq!(result.exit, 0);
        result
    }
    fn run(
        &self,
        peer: Arc<impl Handler>,
        out: &impl std::os::fd::AsFd,
        err: &impl std::os::fd::AsFd,
    ) -> Outcome {
        let guard = ServerGuard::acquire(&self.scratch).unwrap();
        let (server, mut provider) = serve(self, &guard, peer);
        let result = self.invoke(&mut provider, out, err);
        server.close().unwrap();
        result
    }
    fn invoke(
        &self,
        provider: &mut impl Provider,
        out: &impl std::os::fd::AsFd,
        err: &impl std::os::fd::AsFd,
    ) -> Outcome {
        let (input, mut writer) = pipe().unwrap();
        writer.write_all(self.input.as_bytes()).unwrap();
        drop(writer);
        run(
            &self.entry(),
            Streams::new(&input, out, err),
            &mut Route(self.at.clone()),
            provider,
            |_| true,
        )
    }
}
const INPUT: &str = concat!(
    r#"{"session_id":"s","#,
    r#""cwd":"/fixture","#,
    r#""hook_event_name":"Stop"}"#,
);
const CHILD_STOP: &str = concat!(
    r#"{"session_id":"s","#,
    r#""agent_id":"child","#,
    r#""cwd":"/fixture","#,
    r#""hook_event_name":"SubagentStop"}"#,
);

struct Route(Location);
impl Roots for Route {
    fn get(&mut self, _: &JsString) -> Option<Location> {
        None
    }
    fn locate(&mut self, _: &JsString) -> Option<Location> {
        Some(self.0.clone())
    }
    fn set(&mut self, _: &JsString, _: &Location) {}
    fn forget(&mut self, _: &JsString) {}
}

fn serve<'a>(
    f: &'a Fixture,
    guard: &'a ServerGuard,
    peer: Arc<impl Handler>,
) -> (Server<'a>, join::Native) {
    let (server, owner) = listen(f, guard, peer);
    (server, join::engine(f, owner))
}

fn listen<'a>(
    f: &'a Fixture,
    guard: &'a ServerGuard,
    peer: Arc<impl Handler>,
) -> (Server<'a>, socket::Pong) {
    let server = Server::bind(&f.scratch, guard.lifetime_file(), peer).unwrap();
    server.ready();
    let owner = socket::ping(&f.scratch, Instant::now() + Duration::from_secs(2)).unwrap();
    (server, owner)
}

// Initial admission is native. Only subsequent engine controls use tag 9.
fn engine_reply(
    req: Request,
    answer: impl FnOnce(String, squeal_hooks::Hook) -> Result<Reply, socket::Refusal>,
) -> socket::Reply {
    use socket::native::{Operation, Reply as Envelope, Route};
    match req {
        Request::Native { op, hook, .. } => {
            let Operation::Admit {
                engine: Some(id), ..
            } = &op
            else {
                panic!()
            };
            let reply = answer(id.clone(), hook.clone())?;
            Envelope::Hook {
                route: Route::Engine(id.clone()),
                reply,
            }
            .encode(&op, &hook)
        }
        Request::Hook {
            registration, hook, ..
        } => Ok(answer(registration, hook)?.encode()?),
        _ => panic!(),
    }
}

fn verdict(accepted: bool) -> Reply {
    Reply::Verdict {
        report: report(),
        accepted,
    }
}

#[test]
fn only_the_pinned_codex_child_votes_for_suppressed_news_after_poll() {
    struct Child(Mutex<Vec<Action>>, Reply, Reply);
    impl Handler for Child {
        fn handle(&self, req: Request, _: Instant) -> socket::Reply {
            engine_reply(req, |_, hook| {
                assert!(hook.agent == "child" && hook.session == "s");
                let mut seen = self.0.lock().unwrap();
                seen.push(hook.action);
                Ok(match seen.len() {
                    1 => pending(1),
                    2 => self.1.clone(),
                    _ => self.2.clone(),
                })
            })
        }
    }
    let mut f = Fixture::new();
    f.input = CHILD_STOP;
    let unheld = Reply::Answer {
        generation: Some(generation()),
        report: None,
        answer: Answer::Silent,
    };
    let changed = Reply::Answer {
        generation: Some(Generation(format!("g{}", "3".repeat(32)))),
        report: Some(report()),
        answer: Answer::Silent,
    };
    let silent = || held(Answer::Silent);
    use Decision::{Miss, Silent};
    use Harness::{ClaudeCode, Codex};
    let yes = Some(true);
    let g = || Some(generation());
    for (host, pin, answer, ack, decision, vote, confirmed) in [
        (Codex, g(), silent(), verdict(true), Silent, yes, yes),
        (Codex, g(), silent(), Reply::Miss, Silent, yes, None),
        (Codex, g(), unheld, Reply::Miss, Silent, None, None),
        (Codex, g(), changed, Reply::Miss, Miss, None, None),
        (ClaudeCode, g(), silent(), verdict(false), Miss, None, None),
    ] {
        f.pin = pin;
        f.options.harness = host;
        f.name = if host == Codex {
            "subagent-stop"
        } else {
            "stop"
        };
        let peer = Arc::new(Child(Mutex::default(), answer, ack));
        let result = f.quiet(peer.clone());
        assert_eq!((result.decision, result.verdict), (decision, confirmed));
        let seen = peer.0.lock().unwrap();
        assert!(matches!(&seen[0], Action::Prepare(p) if p.generation == f.pin));
        assert!(seen[1] == Action::Poll(wait(1)));
        let expected = vote.map(|accepted| Action::Verdict {
            report: report(),
            accepted,
        });
        assert!(&seen[2..] == expected.as_slice());
    }
}
