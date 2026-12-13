//! Synthetic handler only. No challenge authority, service admission or stores.
use super::*;
use crate::{
    launch::ServerGuard,
    observer_proof::{Binding, Frozen, Window},
    socket::{
        Handler, Lifecycle, Pong, Reply, Request, Scratch, Server,
        message::{now_ms, reply, transfer_tests::open},
        native::{Route, Stamp},
        ping,
    },
};
use squeal_hooks::{Answer, Generation, WaitId};
use std::{
    fs,
    os::unix::{fs::PermissionsExt, net::UnixStream},
    path::{Path, PathBuf},
    process::Command,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

fn stamp() -> Stamp {
    Stamp {
        generation: Generation(format!("g{}", "ab".repeat(16))),
        turn: 1,
        leave: None,
    }
}

fn pending() -> HookReply {
    HookReply::Pending {
        wait: WaitId(format!("w{}", "ef".repeat(16))),
        retry_ms: 10,
    }
}

fn terminal() -> HookReply {
    HookReply::Answer {
        generation: Some(stamp().generation),
        report: None,
        answer: Answer::Silent,
    }
}

struct Script {
    root: PathBuf,
    calls: Mutex<Vec<(u8, Instant)>>,
    bad_echo: bool,
    result: Reply,
}

impl Handler for Script {
    fn handle(&self, request: Request, by: Instant) -> Reply {
        let Request::Transfer(Incoming(incoming)) = request else {
            panic!()
        };
        let mut calls = self.calls.lock().unwrap();
        match incoming {
            Ok(Message::Open(o)) => {
                calls.push((OPEN, by));
                assert!(
                    o.settings.root == self.root
                        && o.hook == open().hook
                        && o.secret == open().secret
                );
                Ok(echo(&Echo {
                    nonce: Nonce([9; 32]),
                    opening: if self.bad_echo {
                        Opening([0; 32])
                    } else {
                        o.opening
                    },
                }))
            }
            Ok(Message::Finish(f)) => {
                calls.push((FINISH, by));
                assert!(f.nonce == Nonce([9; 32]) && f.secret == [7; 32] && f.progress == [8; 3]);
                self.result.clone()
            }
            Err(nonce) => {
                assert!(nonce == Nonce([9; 32]));
                calls.push((0, by));
                // Even a handler returning a plausible success cannot acknowledge this.
                self.result.clone()
            }
        }
    }
}

fn fixture(bad_echo: bool, result: Reply, test: impl FnOnce(&Scratch, &Server<'_>, &Script)) {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
    assert!(
        Command::new("sh")
            .args(["-c", "umask 077; exec git init -q"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .current_dir(&root)
            .status()
            .unwrap()
            .success()
    );
    let scratch = Scratch::initialize(&root).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let script = Arc::new(Script {
        root,
        calls: Mutex::default(),
        bad_echo,
        result,
    });
    let server = Server::bind(&scratch, guard.lifetime_file(), script.clone()).unwrap();
    test(&scratch, &server, &script);
    server.close().unwrap();
}

fn window() -> Window {
    let now = Instant::now();
    Window::new(now, now + Duration::from_secs(30)).unwrap()
}

fn run(
    scratch: &Scratch,
    pong: &Pong,
    root: &Path,
    window: Window,
    selected: Option<&Route>,
) -> io::Result<Result<(Route, HookReply), Refusal>> {
    let frozen = Frozen::new(
        Binding::new(b"fixture").unwrap(),
        &pong.incarnation,
        &[8; 3],
        [7; 32],
        window,
    )
    .unwrap();
    let mut o = open();
    o.settings.root = root.into();
    o.opening = frozen.opening();
    send(
        scratch,
        pong,
        window,
        o,
        frozen,
        (&stamp(), selected),
        || Ok(()),
    )
}

fn success(route: &Route, reply: HookReply) -> Reply {
    FinishReply {
        route,
        hook: &open().hook,
        stamp: &stamp(),
    }
    .encode(reply)
}

#[test]
fn receiver_selects_once_on_the_same_ready_server_by_the_original_deadline() {
    let engine = Route::Engine("aa".repeat(16));
    for (route, reply) in [
        (Route::Unbound, pending()),
        (Route::History(format!("h{}", "cd".repeat(16))), terminal()),
        (engine.clone(), terminal()),
        (engine, pending()),
    ] {
        fixture(
            false,
            success(&route, reply.clone()),
            |scratch, server, script| {
                server.ready();
                let pong = ping(scratch, window().deadline()).unwrap();
                let now = Instant::now();
                let w = Window::new(now, now + Duration::from_secs(1)).unwrap();
                let result = run(scratch, &pong, &script.root, w, None).unwrap();
                assert!(result == Ok((route.clone(), reply.clone())));
                let calls = script.calls.lock().unwrap();
                assert!(matches!(&calls[..], [(OPEN, _), (FINISH, _)]));
                assert!(
                    calls
                        .iter()
                        .all(|(_, d)| *d <= w.deadline() + Duration::from_millis(2))
                );
            },
        );
    }
}

#[test]
fn invalid_peer_root_or_echo_never_releases_finish() {
    fixture(true, Err(Refusal::Failed), |scratch, server, script| {
        let starting = ping(scratch, window().deadline()).unwrap();
        server.ready();
        let call = |owner: &Pong, root: &Path| run(scratch, owner, root, window(), None);
        assert!(call(&starting, &script.root).is_err());
        let pong = ping(scratch, window().deadline()).unwrap();
        let mut other = pong.clone();
        other.incarnation = "00".repeat(16);
        assert!(call(&other, &script.root).is_err());
        assert!(call(&pong, &script.root.join("absent")).is_err());
        assert!(script.calls.lock().unwrap().is_empty());
        assert!(matches!(
            call(&pong, &script.root),
            Ok(Err(Refusal::Invalid))
        ));
        server.stopping();
        assert!(matches!(
            call(&pong, &script.root),
            Ok(Err(Refusal::Unavailable))
        ));
        assert_eq!(
            ping(scratch, window().deadline()).unwrap().lifecycle,
            Lifecycle::Stopping
        );
        assert!(matches!(&script.calls.lock().unwrap()[..], [(OPEN, _)]));
    });
}

#[test]
fn malformed_material_spends_by_nonce_but_cannot_succeed() {
    fixture(
        false,
        success(&Route::Unbound, pending()),
        |scratch, server, script| {
            server.ready();
            let end = window().deadline();
            let mut stream = UnixStream::connect(scratch.socket().unwrap()).unwrap();
            stream.set_nonblocking(true).unwrap();
            let hello = transport::read_frame(&mut stream, 512, end).unwrap();
            let token = server.incarnation();
            assert!(hello[3] == token);
            let body = array![
                1,
                VERSION,
                scratch.clone_id(),
                token,
                now_ms().unwrap() + 1500,
                array!["09".repeat(32), "bad"]
            ];
            let bytes = transport::command(FINISH, &body).unwrap();
            transport::write(&mut stream, &bytes, end).unwrap();
            let result =
                reply(token, transport::read_frame(&mut stream, 512, end).unwrap()).unwrap();
            assert!(result == Err(Refusal::Invalid));
            assert!(matches!(&script.calls.lock().unwrap()[..], [(0, _)]));
        },
    );
}

#[test]
fn a_valid_native_reply_is_not_enough_to_accept_finish() {
    let engine = Route::Engine("aa".repeat(16));
    let other = Route::Engine("bb".repeat(16));
    let raw = |r: HookReply| {
        Ok(object! {"native" => array!["admit", "aa".repeat(16), r.encode().unwrap()]})
    };
    let changed = HookReply::Answer {
        generation: Some(Generation(format!("g{}", "cc".repeat(16)))),
        report: None,
        answer: Answer::Silent,
    };
    let wrong_host = HookReply::Answer {
        generation: Some(stamp().generation),
        report: None,
        answer: Answer::Block("wrong harness".into()),
    };
    for (result, selected) in [
        (success(&engine, pending()), Some(&other)),
        (raw(changed), None),
        (raw(wrong_host), None),
    ] {
        fixture(false, result, |scratch, server, script| {
            server.ready();
            let pong = ping(scratch, window().deadline()).unwrap();
            let result = run(scratch, &pong, &script.root, window(), selected);
            assert!(result.is_err_and(|e| e.kind() == io::ErrorKind::InvalidData));
            assert!(matches!(
                &script.calls.lock().unwrap()[..],
                [(OPEN, _), (FINISH, _)]
            ));
        });
    }
    let history = Route::History(format!("h{}", "cd".repeat(16)));
    for bad in [
        success(&history, pending()),
        raw(HookReply::Miss),
        Ok(object! {}),
    ] {
        assert!(check_finish(&bad.unwrap()).is_err());
    }
}

#[test]
fn only_a_bounded_live_envelope_can_deliver_a_nonce() {
    use crate::socket::message::receive;
    fixture(false, Err(Refusal::Unavailable), |scratch, server, _| {
        let token = server.incarnation();
        let now = now_ms().unwrap();
        let packet = |ms, n| {
            let fields = array!["09".repeat(32), "00".repeat(32), "x".repeat(n)];
            transport::command(
                FINISH,
                &array![1, VERSION, scratch.clone_id(), token, ms, fields],
            )
            .unwrap()
        };
        let limit = transport::MAX_REQUEST - packet(now, 0).len();
        let by = Instant::now() + Duration::from_secs(1);
        let read = |frame: &[u8]| receive(frame, scratch, token, by);
        for bytes in [
            packet(now, 2),
            packet(now + 5000, 2),
            packet(now + 1900, limit + 1),
        ] {
            assert!(read(&bytes).is_err());
        }
        let mut bytes = packet(now + 1900, limit);
        let (req, end) = read(&bytes).unwrap();
        assert_eq!(end, by);
        assert!(req.packet(scratch.clone_id(), token, by).is_err());
        assert!(matches!(req, Request::Transfer(Incoming(Err(_)))));
        for tag in [9, 10, 11, 12] {
            bytes[4] = tag;
            assert!(read(&bytes).is_err());
        }
    });
}
