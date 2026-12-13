//! The real child exchange with a synthetic decision, real pins and writers.
use super::*;
use crate::{
    consumers::{self, Slot},
    launch::ServerGuard,
    receipts::Private,
    service::hooks::Call,
    settlement::Bundle,
    socket::{
        self, Settings,
        native::{Prior, Reply as Native, Route},
    },
    writer::{Completion, Job, Priority, Writers, snapshot},
};
use squeal_hooks::{Action, Answer, Event, Harness, Hook, Origin, Prepare, Reply, ReportId};
use squeal_store::{StoreKind, layout};
use std::{
    fs, net::Shutdown, ops::ControlFlow, os::unix::fs::PermissionsExt, process::Command, sync::Arc,
    thread, time::Duration,
};

const TOKEN: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";
fn end() -> Instant {
    Instant::now() + LIMIT
}
fn streams() -> (UnixStream, UnixStream) {
    let (a, b) = UnixStream::pair().unwrap();
    a.set_nonblocking(true).unwrap();
    b.set_nonblocking(true).unwrap();
    (a, b)
}
struct Fixture {
    _dir: tempfile::TempDir,
    scratch: Scratch,
    settings: Settings,
}
impl Fixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().canonicalize().unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        assert!(
            Command::new("sh")
                .args(["-c", "umask 077; exec git init -q"])
                .env_clear()
                .env("GIT_NO_REPLACE_OBJECTS", "1")
                .env("PATH", "/usr/bin:/bin")
                .current_dir(&root)
                .status()
                .unwrap()
                .success()
        );
        let scratch = Scratch::initialize(&root).unwrap();
        let settings = Settings {
            root,
            home: "/tmp".into(),
            git: "/usr/bin/git".into(),
            node: "/usr/bin/true".into(),
            bundle: "/usr/bin/true".into(),
            env: [("PATH".into(), "/usr/bin:/bin".into())].into(),
        };
        Self {
            _dir: dir,
            scratch,
            settings,
        }
    }
    fn start(&self) -> Request {
        Request::Native {
            settings: self.settings.clone(),
            op: Operation::Preflight,
            hook: Hook {
                harness: Harness::ClaudeCode,
                session: "s".into(),
                agent: "main".into(),
                action: Action::Prepare(Box::new(Prepare {
                    generation: None,
                    started_ms: 1,
                    process: None,
                    command: "squeal".into(),
                    skill: None,
                    event: Event::Start { source: None },
                })),
            },
        }
    }
    fn register(&self, agent: &str) -> (consumers::Pin, Request) {
        let _guard = ServerGuard::acquire(&self.scratch).unwrap();
        let writers = Writers::open(&self.scratch).unwrap();
        let id = layout::worktree_id_of_real_path(self.settings.root.to_str().unwrap());
        let key = consumers::Key::new(&id, "s", agent).unwrap();
        let job = Job::new(id, Priority::Edit, move |tx| {
            let c = consumers::open(
                tx,
                &key,
                &Origin::Start { source: None },
                &consumers::Facts::new(1, Harness::ClaudeCode),
            )?
            .consumer;
            let leave = if key.identity().agent_id == "main" {
                None
            } else {
                Some(c.mark_leaving(tx, 2)?)
            };
            let stamp = c.turn_stamp(tx)?.stamp(leave);
            Ok((c, stamp))
        });
        let mut ticket = writers.writer(StoreKind::Main).submit(job).unwrap();
        writers.close().unwrap();
        let Some(Completion::Committed((c, stamp))) = ticket.poll() else {
            panic!("register")
        };
        let mut request = self.start();
        let Request::Native { op, hook, .. } = &mut request else {
            unreachable!()
        };
        hook.agent = agent.into();
        let Action::Prepare(p) = &mut hook.action else {
            unreachable!()
        };
        p.generation = Some(c.generation().clone());
        let prior = if agent == "main" {
            Prior::Paired
        } else {
            p.event = Event::SubagentStop {
                active: false,
                fork: false,
            };
            Prior::Expected(stamp)
        };
        *op = Operation::Admit {
            engine: None,
            prior,
        };
        (c, request)
    }
    fn packet(&self, r: &Request, by: Instant) -> Vec<u8> {
        native::encode_request(&self.scratch, TOKEN, r, by).unwrap()
    }
    fn child(&self, mut stream: UnixStream) -> io::Result<()> {
        serve(&mut stream, &self.scratch, TOKEN, end(), |request, by| {
            private::prepare(
                &self.scratch,
                TOKEN,
                request,
                by,
                |scratch, settings, _, op, end| {
                    assert!(settings == &self.settings);
                    assert_eq!(by, end);
                    if *op == Operation::Preflight {
                        return Ok(ControlFlow::Break(true));
                    }
                    Ok(ControlFlow::Continue((
                        by,
                        Private::open(scratch, &settings.root, end).unwrap(),
                    )))
                },
                hold,
            )
        })
    }
    fn reply(&self, client: &mut UnixStream, request: &Request) -> Native {
        let body = transport::read_body(client, transport::MAX_REPLY, end()).unwrap();
        native::decode_reply(TOKEN, request, &body)
            .unwrap()
            .unwrap()
    }
}

fn hold(ctx: &mut Call<'_>, hook: &Hook, op: &Operation, by: Instant) -> Result<Native, Refusal> {
    assert_eq!(ctx.deadline, by);
    assert!(ctx.engine().is_err());
    assert_eq!(
        ServerGuard::acquire(ctx.scratch).unwrap_err().kind(),
        io::ErrorKind::WouldBlock
    );
    let Operation::Admit { prior, .. } = op else {
        panic!("wrong operation")
    };
    let (c, p) = ctx.pins.as_ref().unwrap();
    let lease = ctx.book.reserve(p, by).unwrap();
    let bundle = snapshot(ctx.scratch, StoreKind::Main, |tx| {
        let mark = consumers::compare_prior(tx, &ctx.key, Some(c), hook, prior)?;
        let clear = c.read(tx, Slot::RegistrationOwed)?.clear();
        let bundle = Bundle::new(c).registration(clear, |_, _| Ok(())).unwrap();
        match mark {
            None => Ok(bundle),
            Some(mark) => bundle
                .heard_at_stop(tx, true)?
                .end_marked_child_after_acceptance(tx, mark, |_| Ok(true)),
        }
    })
    .unwrap();
    let report = ctx.book.offer(lease, bundle).unwrap();
    Ok(Native::Hook {
        route: Route::Private,
        reply: Reply::Answer {
            report: Some(report),
            generation: Some(c.generation().clone()),
            answer: Answer::Context("owed".into()),
        },
    })
}

#[path = "votes.rs"]
mod votes;

#[test]
fn invalid_settings_must_not_acquire_or_invalidate_private_authority() {
    let f = Fixture::new();
    let mut request = f.start();
    let Request::Native { settings, .. } = &mut request else {
        unreachable!()
    };
    settings.env.clear();
    let (mut client, mut child) = streams();
    transport::write(&mut client, &f.packet(&request, end()), end()).unwrap();
    serve(&mut child, &f.scratch, TOKEN, end(), |request, by| {
        private::prepare::<()>(
            &f.scratch,
            TOKEN,
            request,
            by,
            |_, _, _, _, _| panic!("access attempted"),
            |_, _, _, _| unreachable!(),
        )
    })
    .unwrap();
    let body = transport::read_body(&mut client, transport::MAX_REPLY, end()).unwrap();
    assert!(matches!(
        native::decode_reply(TOKEN, &request, &body),
        Ok(Err(Refusal::Invalid))
    ));
}

#[test]
fn initial_preflight_has_no_stamp_or_writers() {
    let f = Fixture::new();
    let r = f.start();
    let (mut client, child) = streams();
    transport::write(&mut client, &f.packet(&r, end()), end()).unwrap();
    f.child(child).unwrap();
    assert!(matches!(
        f.reply(&mut client, &r),
        Native::Prelude {
            eligible: true,
            stamp: None
        }
    ));
    for k in StoreKind::ALL {
        assert_eq!(f.scratch.database(k).unwrap().metadata().unwrap().len(), 0);
    }
}

#[test]
fn expired_first_packet_or_verdict_first_never_reaches_access() {
    let f = Fixture::new();
    let mut r = f.start();
    let expired = f.packet(&r, Instant::now() + Duration::from_millis(30));
    thread::sleep(Duration::from_millis(50));
    let Request::Native { op, hook, .. } = &mut r else {
        unreachable!()
    };
    *op = Operation::PrivateVerdict;
    hook.action = Action::Verdict {
        report: ReportId(format!("r{TOKEN}")),
        accepted: true,
    };
    for frame in [expired, f.packet(&r, end())] {
        let (mut client, mut child) = streams();
        transport::write(&mut client, &frame, end()).unwrap();
        assert!(
            serve(&mut child, &f.scratch, TOKEN, end(), |_, _| panic!(
                "driver called"
            ))
            .is_err()
        );
    }
}
