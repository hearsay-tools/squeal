//! Real socket, native exchange, attended shell and stream verdict. The
//! fixture supplies only the already-selected Ready owner and registration.
use super::*;
use crate::{
    invocation::{self, Admission, Entry, Prepared, Provider, Streams, native, plan},
    session_roots::SessionRoots,
};
use squeal_hooks::shell::{Fault, Input, Location, Options};
use std::io::{Read, Write as _, pipe};

struct Owner<'a> {
    live: &'a Live,
    lock: Option<waiter_lock::WaiterLock>,
}

impl Provider for Owner<'_> {
    fn prepare(&mut self, request: Admission<'_>) -> Result<Option<Prepared>, Fault> {
        let scratch = &self.live.f.service.scratch;
        let key = plan::key(request.call())?;
        self.lock = waiter_lock::acquire(scratch, &key).unwrap();
        if self.lock.is_none() {
            return Ok(None);
        }
        let stamp = plan::observed(scratch, request.call())?.unwrap();
        let generation = stamp.generation.clone();
        let client = native::Client {
            scratch: scratch.clone(),
            settings: self.live.f.settings.clone(),
            target: native::Target::Ready(socket::ping(scratch, end()).unwrap()),
            anchor: self.live.f.settings.root.clone(),
            dev: PathBuf::new(),
            deadline: request.by(),
        };
        request
            .admit_ready(
                client,
                Some(self.live.id.clone()),
                Prior::Expected(stamp),
                Some(generation),
                false,
            )
            .map(Some)
    }
    fn end_session(&mut self, _: &Input, _: &[Location], _: &Entry) -> Result<(), Fault> {
        unreachable!()
    }
}

fn waiter(l: &Live) -> (invocation::Outcome, String) {
    let root = &l.f.settings.root;
    let mut roots = SessionRoots::new(
        &root.parent().unwrap().join("owners"),
        root,
        Harness::ClaudeCode,
        &[(root, &l.f.service.scratch)],
    )
    .unwrap();
    let options = Options::new(Harness::ClaudeCode, "sq".into(), |key| {
        (key == "CLAUDE_CODE_SESSION_ATTENDED").then_some("1")
    });
    let entry = Entry {
        name: "waiter",
        options: &options,
        process: None,
        started_ms: hooks::now().unwrap(),
        deadline: end(),
        cancelled: &Default::default(),
    };
    let (input, mut send) = pipe().unwrap();
    let payload = squeal_json::object! {
        "session_id" => "s",
        "cwd" => root.to_str().unwrap(),
        "hook_event_name" => "Stop"
    };
    send.write_all(squeal_json::to_string(&payload).as_bytes())
        .unwrap();
    drop(send);
    let (mut output, out) = pipe().unwrap();
    let (mut error, err) = pipe().unwrap();
    let outcome = invocation::run(
        &entry,
        Streams::new(&input, &out, &err),
        &mut roots,
        &mut Owner {
            live: l,
            lock: None,
        },
        |_| true,
    );
    drop((out, err));
    assert_eq!(output.read(&mut [0]).unwrap(), 0);
    let mut text = String::new();
    error.read_to_string(&mut text).unwrap();
    (outcome, text)
}

struct Trace(Arc<Live>, mpsc::Sender<&'static str>);
impl Handler for Trace {
    fn handle(&self, req: Request, by: Instant) -> socket::Reply {
        let step = match &req {
            Request::Native {
                op: Operation::Admit {
                    engine: Some(_), ..
                },
                ..
            } => "admit",
            Request::Hook { hook, .. } => match hook.action {
                Action::Poll(_) => "poll",
                Action::Verdict { accepted: true, .. } => "vote",
                _ => "unexpected",
            },
            _ => "unexpected",
        };
        let result = self.0.f.service.dispatch(req, by);
        self.1
            .send(if result.is_ok() { step } else { "refused" })
            .unwrap();
        result
    }
}

fn blocked(l: &Live) -> String {
    l.edit(cuts::BLOCK);
    wait(|| l.handle.temp().join("entered").exists());
    l.handle.hook_status(end()).unwrap().files[0].key.clone()
}
fn release(l: &Live) {
    fs::write(l.handle.temp().join("go"), "").unwrap();
    l.settled();
}
fn stop(s: &Session<'_>) {
    // The usual 500ms grace has elapsed, but the test is still running.
    let mut action = s.action(
        Event::Stop {
            active: false,
            guarded: false,
        },
        550,
    );
    let Action::Prepare(p) = &mut action else {
        unreachable!()
    };
    p.generation = None;
    let reply = admit_action(s, action).unwrap();
    quiet(reply);
}
fn quiet(reply: Reply) {
    assert!(
        matches!(
            reply,
            Reply::Answer {
                answer: Answer::Silent,
                report: None,
                ..
            }
        ),
        "{:?}",
        reply.encode()
    );
}
fn saved(s: &Session<'_>, key: String) {
    assert_eq!(
        s.idle().unwrap().owed,
        [(FILE.into(), Saved::Key(Some(key.into())))].into()
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn attended_waiter_during_guarded_fast_end_tells_once() {
    let l = Arc::new(Live::new());
    let s = l.session("s", Harness::ClaudeCode);
    let Reply::Answer {
        report: Some(header),
        ..
    } = s
        .call(s.action(Event::Prompt { interactive: true }, 0))
        .unwrap()
    else {
        panic!("expected opening")
    };
    s.vote(header, true);
    let sibling = linked(&s);
    let engine = engine(&s);
    let (_, pin) = restored(&l.f.service, &engine, s.who.action.clone());
    let (tx, rx) = mpsc::channel();
    let server = Server::bind(
        &l.f.service.scratch,
        l.f._guard.lifetime_file(),
        Arc::new(Trace(l.clone(), tx)),
    )
    .unwrap();
    server.ready();
    let key = blocked(&l);
    let stalled = l.f.stall();
    let (outcome, text) = thread::scope(|scope| {
        let fast = scope.spawn(|| stop(&s));
        wait(|| {
            fast.is_finished()
                || engine.book.quiescent(&pin) == Err(receipts::Error::Busy)
                    && l.f.service.writers[0].stats().depth > 0
        });
        assert!(!fast.is_finished(), "Stop never entered End");
        let first = scope.spawn(|| waiter(&l));
        for step in ["admit", "poll"] {
            assert_eq!(rx.recv_timeout(Duration::from_secs(1)).unwrap(), step);
        }
        let (other, text) = waiter(&l);
        assert_eq!((other.exit, text.as_str()), (0, ""));
        stalled.send(()).unwrap();
        fast.join().unwrap();
        engine.book.current(&pin).unwrap();
        saved(&s, key);
        release(&l);
        first.join().unwrap()
    });
    server.close().unwrap();
    assert_eq!(
        (outcome.exit, outcome.verdict),
        (2, Some(true)),
        "{outcome:?}: {text}"
    );
    assert_eq!(
        text.matches("FAIL  [app] x.test.mjs > first error").count(),
        1,
        "{text}"
    );
    let mut rest = rx.try_iter().collect::<Vec<_>>();
    assert_eq!(rest.pop(), Some("vote"));
    assert!(!rest.is_empty() && rest.iter().all(|step| *step == "poll"));
    assert!(s.idle().is_none());
    sibling();
    quiet(
        s.call(s.action(Event::PostToolBatch { edited: false }, 0))
            .unwrap(),
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn pre_end_wait_and_ready_first_admit_both_use_the_saved_key() {
    for before in [true, false] {
        let l = Live::new();
        let s = l.session("s", Harness::ClaudeCode);
        let key = blocked(&l);
        let first = before.then(|| pending(admit(&s).unwrap()));
        stop(&s);
        saved(&s, key);
        release(&l);
        let reply = match first {
            Some(wait) => s.call(Action::Poll(wait)),
            None => admit(&s),
        }
        .unwrap();
        let Reply::Answer {
            answer: Answer::Wake(text),
            report: Some(report),
            ..
        } = reply
        else {
            panic!("expected immediate wake")
        };
        assert!(text.as_str().unwrap().contains("first error"));
        s.vote(report, true);
        assert!(s.idle().is_none());
    }
}

// Same clone and agent, another session on its linked worktree. A wake or lost token
// here would also fail: this waiter must still be parked after A is paid.
fn linked<'a>(s: &'a Session<'_>) -> impl FnOnce() + 'a {
    let mut settings = s.f.settings.clone();
    repo::git(
        &settings.root,
        &["worktree", "add", "-q", "--detach", "../other"],
    );
    settings.root = settings.root.parent().unwrap().join("other");
    let registration = s.f.service.register(settings.clone(), None, end()).unwrap()["registration"]
        .as_str()
        .unwrap()
        .to_owned();
    let generation = resume(&s.f.service, &settings, Harness::ClaudeCode, "b");
    let call = move |action| {
        let request = Request::Hook {
            root: settings.root.clone(),
            registration: registration.clone(),
            hook: Hook {
                session: "b".into(),
                ..s.hook(action)
            },
        };
        Reply::decode(&s.f.service.dispatch(request, end()).unwrap()).unwrap()
    };
    let Action::Prepare(mut prepare) = s.wait() else {
        unreachable!()
    };
    prepare.generation = Some(generation);
    let first = pending(call(Action::Prepare(prepare)));
    move || {
        let next = pending(call(Action::Poll(first)));
        call(Action::Cancel(next));
    }
}
