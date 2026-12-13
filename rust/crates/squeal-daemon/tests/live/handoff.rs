//! 032-57: drive the actual ensure loop through controlled endpoint changes.
//! No Rust launcher record or hook claim yet. See NOTES.md for the projection.
use squeal_daemon::{
    launch::{self, Launch, ServerGuard},
    scratch::Scratch,
    socket::{
        self, Handler,
        Lifecycle::{Ready, Starting, Stopping},
        Refusal, Reply, Request, Server,
    },
};
use squeal_json::Value;
use std::{
    fs::OpenOptions,
    os::unix::fs::OpenOptionsExt,
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering::SeqCst},
    },
    time::{Duration, Instant},
};

#[derive(Default)]
struct Calls(AtomicUsize);
impl Handler for Calls {
    fn handle(&self, _: Request, _: Instant) -> Reply {
        self.0.fetch_add(1, SeqCst);
        Err(Refusal::Invalid)
    }
}

#[test]
fn join_the_registered_successor() {
    let _exclusive = super::CHILDREN.lock().unwrap();
    let vectors = squeal_json::parse(include_str!(
        "../../../../../test/contracts/start-handoff/cases.json"
    ))
    .unwrap();
    let cases = vectors.as_array().unwrap();
    assert_eq!(cases.len(), 12);
    let tmp = super::repo();
    let scratch = Scratch::initialize(&tmp.path().join("repo").canonicalize().unwrap()).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    for case in cases {
        eprintln!("{}", case["name"].as_str().unwrap());
        replay(&scratch, &guard, case);
    }
}

fn replay(s: &Scratch, guard: &ServerGuard, case: &Value) {
    let claim = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NOFOLLOW)
        .open(s.launch_lock().unwrap())
        .unwrap();
    claim.try_lock().unwrap();
    let mut claim = Some(claim);
    let calls = Arc::new(Calls::default());
    let bind = || Server::bind(s, guard.lifetime_file(), calls.clone()).unwrap();
    let mut server = bind();
    let deadline = Instant::now() + Duration::from_secs(5);
    let listener = case["listener"].as_str().unwrap();
    let register = case["register"].as_str().unwrap();
    // There are no persisted handoff records here. Retain the actual stale
    // endpoint identity if the vector supplies a record or a previous ping.
    let predecessor = match listener {
        "successor" if case["record"].is_null() => None,
        "successor" | "predecessor" | "predecessor-ready" => {
            if listener == "predecessor-ready" {
                server.ready();
            } else {
                server.stopping();
            }
            Some(socket::ping(s, deadline).unwrap())
        }
        _ => panic!("unknown listener"),
    };
    // On-stop is an external input, not a decision made by ensure (a ready
    // predecessor would be joined). Start with a new, unready endpoint.
    if register == "on-stop" || (listener == "successor" && predecessor.is_some()) {
        server.close().unwrap();
        server = bind();
    }
    let mut server = Some(server);
    let mut probes = vec![];
    // Also cover the socketless interval in the replacement-before-register
    // schedule. A missing socket does not mean the launch claim is available.
    let mut saw_gap = false;
    let launch = Launch::new(Path::new(env!("CARGO_BIN_EXE_squeal-dev")));
    let joined = launch::ensure(s, &launch, deadline, |s, end| {
        if probes.last() == Some(&Stopping) && register != "during-stopping-ping" {
            if let Some(old) = server.take() {
                old.close()?;
            }
            if register == "during-wait" && !saw_gap {
                let missing = socket::ping(s, end).unwrap_err();
                assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
                saw_gap = true;
                return Err(missing);
            }
            server = Some(bind());
        }
        if register == "after-liveness" && !probes.is_empty() {
            server.as_ref().unwrap().ready();
            drop(claim.take());
        }
        let pong = socket::ping(s, end)?;
        probes.push(pong.lifecycle);
        if pong.lifecycle == Stopping {
            assert_eq!(Some(&pong), predecessor.as_ref());
            if register == "during-stopping-ping" {
                // The old reply is in flight when the successor becomes ready.
                server.take().unwrap().close()?;
                server = Some(bind());
                server.as_ref().unwrap().ready();
            }
        } else if register == "on-stop" || probes.ends_with(&[Starting, Starting]) {
            server.as_ref().unwrap().ready();
        }
        Ok(pong)
    })
    .unwrap();
    match (listener, register) {
        ("successor", "during-wait") => assert_eq!(probes, [Starting, Starting, Ready]),
        ("successor", "after-liveness") | (_, "on-stop") => assert_eq!(probes, [Starting, Ready]),
        ("predecessor", "during-wait") => {
            assert!(saw_gap);
            assert_eq!(probes, [Stopping, Starting, Starting, Ready]);
        }
        ("predecessor", "after-liveness" | "during-stopping-ping") => {
            assert_eq!(probes, [Stopping, Ready])
        }
        _ => panic!("unaccounted schedule: {case:?}"),
    }
    let expected = &case["expected"];
    assert_eq!(expected["newWaiters"], 0);
    assert!(joined.launched.is_none());
    assert_eq!(expected["serving"], "successor");
    if let Some(old) = predecessor {
        assert_ne!(old.incarnation, joined.incarnation);
        assert_eq!(
            socket::call(s, &old, &Request::Shutdown, deadline)
                .unwrap_err()
                .kind(),
            std::io::ErrorKind::InvalidData
        );
    }
    assert_eq!(calls.0.load(SeqCst), 0);
    let serving = socket::ping(s, deadline).unwrap();
    assert_eq!(serving.lifecycle, Ready);
    assert_eq!(serving.incarnation, joined.incarnation);
    server.unwrap().close().unwrap();
}
