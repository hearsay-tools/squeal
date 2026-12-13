use squeal_daemon::{
    invocation::*,
    scratch::Scratch,
    socket::{self, Handler, Request, Server},
};
use squeal_hooks::{
    Action, Answer, Generation, Harness, Process, Reply, ReportId, WaitId,
    shell::{Call, Fault, Input, Location, Options, Roots},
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
        _ => Reply::Verdict {
            report: report(),
            accepted: true,
        },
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
    assert!(
        matches!(&actions[0], Action::Prepare(p) if p.generation==Some(generation()) && p.started_ms==123 && p.process==Some(Process::Pid(42)))
    );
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

struct Peer<F>(Mutex<Vec<Action>>, F);
impl<F: Fn(usize) -> Reply + Send + Sync + 'static> Handler for Peer<F> {
    fn handle(&self, req: Request, _: Instant) -> socket::Reply {
        let Request::Hook {
            registration, hook, ..
        } = req
        else {
            panic!()
        };
        assert_eq!(registration, "a".repeat(32));
        assert!(hook.session == "s" && hook.agent == "main");
        let step = {
            let mut actions = self.0.lock().unwrap();
            actions.push(hook.action);
            actions.len() - 1
        };
        Ok((self.1)(step).encode().unwrap())
    }
}
struct Fixture {
    _dir: tempfile::TempDir,
    scratch: Scratch,
    at: Location,
    options: Options,
    cancelled: Arc<AtomicBool>,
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
        }
    }
    fn entry(&self) -> Entry<'_> {
        Entry {
            name: "waiter",
            options: &self.options,
            process: Some(Process::Pid(42)),
            started_ms: 123,
            deadline: Instant::now() + Duration::from_secs(5),
            cancelled: &self.cancelled,
        }
    }
    fn run(
        &self,
        peer: Arc<impl Handler>,
        out: &impl std::os::fd::AsFd,
        err: &impl std::os::fd::AsFd,
    ) -> Outcome {
        let guard = squeal_daemon::launch::ServerGuard::acquire(&self.scratch).unwrap();
        let server = Server::bind(&self.scratch, guard.lifetime_file(), peer).unwrap();
        server.ready();
        let mut provider = Fake(Binding {
            scratch: self.scratch.clone(),
            owner: socket::ping(&self.scratch, self.entry().deadline).unwrap(),
            registration: "a".repeat(32),
            generation: Some(generation()),
        });
        let (input, mut writer) = pipe().unwrap();
        writer.write_all(INPUT.as_bytes()).unwrap();
        drop(writer);
        let result = run(
            &self.entry(),
            Streams::new(&input, out, err),
            &mut Route(self.at.clone()),
            &mut provider,
            |_| true,
        );
        server.close().unwrap();
        result
    }
}
const INPUT: &str = r#"{"session_id":"s","cwd":"/fixture","hook_event_name":"Stop"}"#;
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
struct Fake(Binding);
impl Provider for Fake {
    fn connect(&mut self, _: &Call, _: &Entry, _: Instant) -> Result<Option<Binding>, Fault> {
        Ok(Some(self.0.clone()))
    }
    fn end_session(&mut self, _: &Input, _: &[Location], _: &Entry) -> Result<(), Fault> {
        panic!()
    }
}
