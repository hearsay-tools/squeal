//! The real inherited entry, with a test-only barrier after private release.
//! Script only the scratch peer. No service authority or actual burn here.
use super::*;
use crate::{
    observer_proof::{Echo, Nonce},
    socket::{
        pair::{
            Pair,
            slow::{self, First},
        },
        transfer::{self, Incoming, Message},
    },
};
use squeal_hooks::WaitId;
use std::{env, os::unix::net::UnixListener, path::Path};

const NONCE: Nonce = Nonce([8; 32]);
const CHILD: &str = "bbccbbccbbccbbccbbccbbccbbccbbcc";
fn barrier(path: &Path) {
    let by = Instant::now() + LIMIT;
    while !path.exists() {
        assert!(Instant::now() < by);
        thread::sleep(Duration::from_millis(1));
    }
}

// Pair::spawn passes the token as a libtest filter, as in slow_peer.rs.
#[test]
fn inherited_bbccbbccbbccbbccbbccbbccbbccbbcc() {
    let args: Vec<_> = env::args_os().skip(1).collect();
    if args.first().is_none_or(|a| a != slow::ENTRY) {
        return;
    }
    let root = Path::new(&args[1]).to_owned();
    pause(move || {
        fs::write(root.join("issued"), []).unwrap();
        barrier(&root.join("ready"));
    });
    let result = inherited(&args[1..]);
    if Path::new(&args[1]).join("cancel").exists() {
        assert_eq!(result.unwrap_err().kind(), io::ErrorKind::ConnectionAborted);
    } else {
        result.unwrap();
    }
}

fn connect(listener: &UnixListener, f: &Fixture, server: &str, by: Instant) -> UnixStream {
    let mut fds = [sys::interest(listener, libc::POLLIN)];
    sys::poll(&mut fds, Some(by)).unwrap();
    let (mut peer, _) = listener.accept().expect("missing observer connection");
    peer.set_nonblocking(true).unwrap();
    let hello = array![1, VERSION, f.scratch.clone_id(), server, "ready"];
    transport::write(&mut peer, &transport::frame(&hello, 512).unwrap(), by).unwrap();
    peer
}

fn receive(peer: &mut UnixStream, f: &Fixture, by: Instant) -> Message {
    let body = transport::read_body(peer, transport::MAX_REQUEST, by).unwrap();
    let frame = [&(body.len() as u32).to_be_bytes()[..], &body].concat();
    let (request, _) = transfer::receive(&frame, &f.scratch, TOKEN, by).unwrap();
    let Request::Transfer(Incoming(Ok(message))) = request else {
        panic!("expected a transfer")
    };
    message
}

fn reply(peer: &mut UnixStream, value: squeal_json::Value, by: Instant) {
    let frame = transport::frame(&array![1, TOKEN, true, value], transport::MAX_REPLY).unwrap();
    transport::write(peer, &frame, by).unwrap();
}

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Pending,
    Terminal,
    Cancel,
    Lost,
    Moved,
    Expired,
    WrongHost,
    WrongGeneration,
}

fn exercise(case: Case) {
    let (f, request) = setup();
    group(&f, 5000);
    handoff(&f, timestamp());
    let by = Instant::now() + OBSERVATION;
    let packet =
        native::encode_request(&f.scratch, CHILD, &request, Instant::now() + LIMIT).unwrap();
    let mut pair = Pair::spawn(
        &env::current_exe().unwrap(),
        &f.scratch,
        &f.settings.root,
        CHILD,
        slow::ENTRY,
        &packet,
        by,
    )
    .unwrap();
    transport::write(&mut pair.stream, &packet, by).unwrap();
    barrier(&f.settings.root.join("issued"));
    assert_eq!(evidence(&f), (true, 1));
    let guard = ServerGuard::acquire(&f.scratch).unwrap();
    let (desk, listener) = socket::owner::Owner::bind(&f.scratch, guard.lifetime_file()).unwrap();
    listener.set_nonblocking(true).unwrap();
    fs::write(f.settings.root.join("ready"), []).unwrap();
    exchange(case, &mut pair, &listener, &f, &request, by);
    if case != Case::Cancel {
        let body = transport::read_body(&mut pair.stream, transport::MAX_REPLY, by).unwrap();
        if matches!(case, Case::Pending | Case::Terminal) {
            let First::Ready { owner, op, reply } =
                slow::forwarded(&f.scratch, CHILD, &request, &body).unwrap()
            else {
                panic!()
            };
            assert_eq!(owner.incarnation, TOKEN);
            let (expected, answer) = success(case, prepare(&request).unwrap().2);
            assert!(op == expected && reply == answer);
        } else {
            assert!(matches!(
                native::decode_reply(CHILD, &request, &body),
                Ok(Err(Refusal::Unavailable))
            ));
        }
    }
    pair.finish().unwrap();
    assert_eq!(evidence(&f), (true, 1));
    assert_eq!(holds(&f), 0);
    let next = listener.accept();
    desk.remove().unwrap();
    assert!(
        next.is_err_and(|e| e.kind() == io::ErrorKind::WouldBlock),
        "unexpected contact"
    );
}

fn exchange(
    case: Case,
    pair: &mut Pair,
    listener: &UnixListener,
    f: &Fixture,
    request: &Request,
    by: Instant,
) {
    drop(connect(listener, f, TOKEN, by)); // 227 selection
    let mut peer = connect(listener, f, TOKEN, by);
    let Message::Open(open) = receive(&mut peer, f, by) else {
        panic!()
    };
    let (hook, prepare, prior) = prepare(request).unwrap();
    assert!(open.settings == f.settings && open.hook == *hook);
    assert_eq!(open.clock.started_ms, prepare.started_ms as u64);
    if case == Case::Cancel {
        fs::write(f.settings.root.join("cancel"), []).unwrap();
        pair.stream.shutdown(Shutdown::Write).unwrap();
    }
    if case == Case::Expired {
        // Withhold the Echo until the shared exchange window closes.
        socket::pair::eof(&mut peer, by).unwrap();
    } else {
        let echo = Echo {
            nonce: NONCE,
            opening: open.opening,
        };
        reply(&mut peer, transfer::echo(&echo), by);
        if case == Case::Moved {
            // New owner at the same path must not get any Finish bytes.
            let mut successor = connect(listener, f, CHILD, by);
            socket::pair::eof(&mut successor, by).unwrap();
        } else if case != Case::Cancel {
            let mut peer = connect(listener, f, TOKEN, by);
            finish(&mut peer, f, by, case, &open, prior);
        }
    }
}

fn finish(
    peer: &mut UnixStream,
    f: &Fixture,
    by: Instant,
    case: Case,
    open: &transfer::Open,
    prior: &Prior,
) {
    let Message::Finish(finish) = receive(peer, f, by) else {
        panic!()
    };
    assert!(finish.nonce == NONCE && finish.secret != open.secret);
    assert!(finish.progress.ends_with(b"suite"));
    // Reconstruct from the actual turn, policy and received clock, not the
    // child's Original. The transcript also commits to this first server.
    let turn = writer::snapshot(&f.scratch, StoreKind::Main, |tx| {
        key(f).resolve(tx)?.unwrap().turn_stamp(tx)
    })
    .unwrap();
    let policy = squeal_policy::load_policy(&f.settings.root);
    let original = crate::observer_data::Original::new(
        f.scratch.clone_id(),
        &f.settings,
        &open.hook,
        &policy,
        &turn,
        open.clock,
    )
    .unwrap();
    let window = crate::observer_proof::Window::new(Instant::now(), by).unwrap();
    let binding = original.binding();
    let transcript = Frozen::new(binding, TOKEN, &finish.progress, finish.secret, window).unwrap();
    assert!(open.opening == transcript.opening());
    match case {
        Case::Pending | Case::Terminal => {
            let (op, answer) = success(case, prior);
            reply(peer, answer.encode(&op, &open.hook).unwrap(), by);
        }
        Case::Lost => (), // Request was read, no answer delivered.
        Case::WrongHost | Case::WrongGeneration => {
            let Prior::Expected(stamp) = prior else {
                panic!()
            };
            // Valid generic Finish responses, invalid for this exact admission.
            let wrong = squeal_hooks::Generation(format!("g{TOKEN}"));
            let (generation, answer) = if case == Case::WrongHost {
                (stamp.generation.clone(), Answer::Continue("wrong".into()))
            } else {
                (wrong, Answer::Silent)
            };
            let payload = Reply::Answer {
                report: None,
                generation: Some(generation),
                answer,
            }
            .encode()
            .unwrap();
            reply(
                peer,
                object! {"native" => array!["admit", TOKEN, payload]},
                by,
            );
        }
        _ => panic!("unexpected Finish"),
    }
}

fn success(case: Case, prior: &Prior) -> (Operation, native::Reply) {
    let Prior::Expected(stamp) = prior else {
        panic!()
    };
    let engine = (case == Case::Terminal).then(|| "cf".repeat(16));
    let op = Operation::Admit {
        engine: engine.clone(),
        prior: prior.clone(),
    };
    let reply = match engine {
        Some(id) => native::Reply::Hook {
            route: Route::Engine(id),
            reply: Reply::Answer {
                report: None,
                generation: Some(stamp.generation.clone()),
                answer: Answer::Block("hold".into()),
            },
        },
        None => native::Reply::Hook {
            route: Route::Unbound,
            reply: Reply::Pending {
                wait: WaitId(format!("w{TOKEN}")),
                retry_ms: 100,
            },
        },
    };
    (op, reply)
}

#[test]
fn inherited_pending_and_engine_answer_keep_entry_and_progress() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    exercise(Case::Pending);
    exercise(Case::Terminal);
}

#[test]
fn cancellation_during_open_suppresses_finish() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    exercise(Case::Cancel);
}

#[test]
fn lost_finish_response_or_server_movement_is_final() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    exercise(Case::Lost);
    exercise(Case::Moved);
}

#[test]
fn expiry_at_open_is_final() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    exercise(Case::Expired);
}

#[test]
fn only_the_original_harness_and_generation_can_answer() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    exercise(Case::WrongHost);
    exercise(Case::WrongGeneration);
}
