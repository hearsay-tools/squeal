use super::protocol::{closed, raw, read, request};
use super::*;
use squeal_hooks::{Harness, Hook, Lifecycle as Life, LifecycleReply, Origin};
use squeal_json::{Value, array};
use std::io::Write;
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

fn start(harness: Harness) -> Hook<Life> {
    Hook {
        harness,
        session: "s".into(),
        agent: "main".into(),
        action: Life::Open {
            process: None,
            origin: Origin::Start {
                source: Some("startup".into()),
            },
        },
    }
}

struct Open(Settings, AtomicUsize);
impl Handler for Open {
    fn handle(&self, req: Request, _: Instant) -> Reply {
        self.1.fetch_add(1, SeqCst);
        let Request::HookOpen { settings, hook, .. } = req else {
            return Err(Refusal::Invalid);
        };
        assert!(settings == self.0 && hook == start(hook.harness));
        // A valid end answer cannot confirm an open.
        if hook.harness == Harness::Codex {
            return Ok(LifecycleReply::Ended(1).encode()?);
        }
        Ok(LifecycleReply::Miss.encode()?)
    }
}

#[test]
fn tag_eleven_accepts_only_native_open_at_a_validated_root() {
    let (tmp, scratch, lock) = fixture();
    let (foreign, _) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let path = root.to_str().unwrap();
    let settings = settings_for(path);
    let desk = Arc::new(Open(settings.clone(), AtomicUsize::new(0)));
    let server = Server::bind(&scratch, &lock, desk.clone()).unwrap();
    server.ready();
    let token = server.incarnation();
    let packet = |root: &str, vars, last| {
        request(
            11,
            VERSION,
            scratch.clone_id(),
            token,
            3000,
            array![
                root,
                "/example",
                "/bin/git",
                "/bin/node",
                "/test/bundle.cjs",
                vars,
                last
            ],
        )
    };
    let open = start(Harness::ClaudeCode).encode().unwrap();
    let mut legacy = raw(&scratch);
    let vars = array![array!["KEY", "private\nvalue"], array!["PATH", "/test"]];
    legacy.write_all(&packet(path, vars, open.clone())).unwrap();
    closed(&mut legacy);
    let checked = |payload| {
        array![
            Value::Null,
            Value::Null,
            array!["absent", Value::Null],
            payload
        ]
    };
    let open = checked(open);
    let mut end = start(Harness::ClaudeCode);
    end.action = Life::EndSession { generation: None };
    for bad in [
        packet(path, array![], Value::Null),
        packet(path, array![], checked(end.encode().unwrap())),
        packet(
            path,
            array![],
            array![Value::Null, Value::Null, Value::Null, open[3].clone()],
        ),
        packet(
            path,
            array![],
            array![
                Value::Null,
                Value::Null,
                array!["absent", "invalid"],
                open[3].clone()
            ],
        ),
        packet(
            path,
            array![],
            array![
                "a".repeat(32),
                format!("h{}", "b".repeat(32)),
                array!["absent", Value::Null],
                open[3].clone()
            ],
        ),
        packet(
            path,
            array![],
            checked(start(Harness::Pi).encode().unwrap()),
        ),
        packet(
            path,
            array![array!["K", "x"], array!["K", "y"]],
            open.clone(),
        ),
        packet(
            foreign.path().canonicalize().unwrap().to_str().unwrap(),
            array![],
            open.clone(),
        ),
        packet(root.join(".").to_str().unwrap(), array![], open.clone()),
    ] {
        let mut stream = raw(&scratch);
        stream.write_all(&bad).unwrap();
        closed(&mut stream);
    }
    assert_eq!(desk.1.load(SeqCst), 0);
    let mut stream = raw(&scratch);
    let vars = array![array!["KEY", "private\nvalue"], array!["PATH", "/test"]];
    stream.write_all(&packet(path, vars, open)).unwrap();
    let miss = LifecycleReply::Miss.encode().unwrap();
    assert_eq!(read(&mut stream), array![1, token, true, miss.clone()]);
    let pin = ping(&scratch, soon()).unwrap();
    let ask = |harness| {
        use squeal_daemon::lifecycle::{OpenPrior, OpenTarget};
        let check = OpenCheck::new(
            OpenTarget::Engine(&"a".repeat(32)),
            OpenPrior::Present(squeal_daemon::socket::native::Stamp {
                generation: squeal_hooks::Generation(format!("g{}", "b".repeat(32))),
                turn: u64::MAX,
                leave: None,
            }),
        );
        let req = Request::HookOpen {
            check,
            settings: settings.clone(),
            hook: start(harness),
        };
        call(&scratch, &pin, &req, soon()).unwrap()
    };
    assert_eq!(ask(Harness::Antigravity), Ok(miss));
    assert_eq!(ask(Harness::Codex), Err(Refusal::Invalid));
    assert_eq!(desk.1.load(SeqCst), 3);
    server.close().unwrap();
}
