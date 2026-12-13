//! 032-57: drive the actual ensure loop through controlled endpoint changes.
//! No Rust launcher record or hook claim yet. See NOTES.md for the projection.
use squeal_daemon::{
    launch::{self, Launch, ServerGuard},
    scratch::Scratch,
    socket::{self, Handler, Lifecycle, Refusal, Reply, Request, Server},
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
    let calls = Arc::new(Calls::default());
    let bind = || Server::bind(s, guard.lifetime_file(), calls.clone()).unwrap();
    let mut server = Some(bind());
    let deadline = Instant::now() + Duration::from_secs(5);
    let listener = case["listener"].as_str().unwrap();
    let register = case["register"].as_str().unwrap();
    let predecessor = match listener {
        "successor" => None,
        "predecessor" | "predecessor-ready" => {
            let old = server.as_ref().unwrap();
            if listener == "predecessor-ready" {
                old.ready()
            } else {
                old.stopping()
            }
            Some(socket::ping(s, deadline).unwrap())
        }
        _ => panic!("unknown listener"),
    };
    // In on-stop schedules the predecessor's stop is an external input,
    // not a decision made by ensure (a ready predecessor would be joined).
    if register == "on-stop" {
        server.take().unwrap().close().unwrap();
        server = Some(bind());
    }
    let mut probes = vec![];
    let launch = Launch::new(Path::new(env!("CARGO_BIN_EXE_squeal-dev")));
    let joined = launch::ensure(s, &launch, deadline, |s, end| {
        let pong = socket::ping(s, end)?;
        probes.push(pong.lifecycle);
        if pong.lifecycle == Lifecycle::Stopping {
            assert_eq!(Some(&pong), predecessor.as_ref());
            // Return the observed old ping even if its socket has since changed.
            server.take().unwrap().close()?;
            server = Some(bind());
        }
        match register {
            "during-wait" if probes.iter().filter(|&&p| p == Lifecycle::Starting).count() < 2 => (),
            "after-liveness" | "during-wait" | "during-stopping-ping" | "on-stop" => {
                server.as_ref().unwrap().ready()
            }
            _ => panic!("unknown registration cut"),
        }
        Ok(pong)
    })
    .unwrap();
    let expected = &case["expected"];
    assert_eq!(expected["newWaiters"], 0);
    assert!(joined.launched.is_none());
    assert_eq!(expected["serving"], "successor");
    assert_eq!(probes.last(), Some(&Lifecycle::Ready));
    assert!(probes.len() >= 2);
    if let Some(old) = predecessor {
        assert_ne!(old.incarnation, joined.incarnation);
        assert!(socket::call(s, &old, &Request::Shutdown, deadline).is_err());
    }
    assert_eq!(calls.0.load(SeqCst), 0);
    let serving = socket::ping(s, deadline).unwrap();
    assert_eq!(serving.lifecycle, Lifecycle::Ready);
    assert_eq!(serving.incarnation, joined.incarnation);
    server.unwrap().close().unwrap();
}
