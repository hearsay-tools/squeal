use super::*;
use crate::socket::{
    self,
    native::Operation,
    pair::slow::{First, forwarded},
};
use squeal_hooks::{Answer, Generation, Reply as H, WaitId};
use std::{io::Write, net::Shutdown, sync::mpsc, thread, time::Duration};

#[path = "fixture.rs"]
mod fixture;
use fixture::Fixture;
#[path = "slow_request.rs"]
mod inputs;
use inputs::slow_request;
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
fn packet(f: &Fixture) -> Vec<u8> {
    native::encode_request(&f.scratch, TOKEN, &slow_request(f), end()).unwrap()
}
fn ready(f: &Fixture) -> Pong {
    Pong {
        lifecycle: Lifecycle::Ready,
        version: VERSION.into(),
        clone_id: f.scratch.clone_id().into(),
        incarnation: "ba".repeat(16),
    }
}

#[test]
fn short_initial_deadline_and_pipelined_or_wrong_input_precede_dispatch() {
    let f = Fixture::new();
    for input in [
        vec![0, 0],
        packet(&f).repeat(2),
        native::encode_request(&f.scratch, TOKEN, &f.start(), end()).unwrap(),
    ] {
        let (mut client, mut child) = streams();
        client.write_all(&input).unwrap();
        let by = Instant::now() + Duration::from_millis(40);
        let error = serve(
            &mut child,
            &f.scratch,
            TOKEN,
            by,
            Entry::capture().unwrap(),
            |_, _, _| panic!("unexpected dispatch"),
        )
        .unwrap_err();
        if input.len() == 2 {
            assert_eq!(error.kind(), io::ErrorKind::TimedOut);
            assert!(Instant::now() >= by);
        }
    }
}

#[test]
fn eof_or_extra_byte_wakes_sleep_and_denies_an_effect_after_the_barrier() {
    let f = Fixture::new();
    for extra in [false, true] {
        let (mut client, mut child) = streams();
        let (started, waiting) = mpsc::channel();
        let (stop, stopped) = mpsc::channel();
        client.write_all(&packet(&f)).unwrap();
        thread::scope(|s| {
            s.spawn(move || {
                waiting.recv_timeout(LIMIT).unwrap();
                if extra {
                    client.write_all(&[0]).unwrap();
                } else {
                    client.shutdown(Shutdown::Write).unwrap();
                }
                stopped.recv_timeout(LIMIT).unwrap();
            });
            let error = serve(
                &mut child,
                &f.scratch,
                TOKEN,
                end(),
                Entry::capture().unwrap(),
                |_, local, watch| {
                    assert_eq!(local.deadline, watch.deadline);
                    assert!(local.deadline > end());
                    watch.check().unwrap();
                    let worker = watch.clone();
                    started.send(()).unwrap();
                    assert_eq!(
                        watch.sleep_until(end()).unwrap_err().kind(),
                        io::ErrorKind::ConnectionAborted
                    );
                    assert!(worker.check().is_err());
                    stop.send(()).unwrap();
                    Err(Refusal::Unavailable)
                },
            )
            .unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::ConnectionAborted);
        });
    }
}

#[test]
fn past_deadline_denies_effect_without_any_readability() {
    let (_client, child) = streams();
    let watch = Watch {
        stream: child.into(),
        deadline: Instant::now(),
    };
    assert_eq!(watch.check().unwrap_err().kind(), io::ErrorKind::TimedOut);
    assert_eq!(
        watch.sleep_until(end()).unwrap_err().kind(),
        io::ErrorKind::TimedOut
    );
}

#[test]
fn only_the_first_live_route_can_carry_pending() {
    let f = Fixture::new();
    let request = slow_request(&f);
    for engine in [Some("ca".repeat(16)), None] {
        let (mut client, mut child) = streams();
        let route = engine
            .clone()
            .map(Route::Engine)
            .unwrap_or_else(|| Route::History(format!("h{TOKEN}")));
        let reply = native::Reply::Hook {
            route,
            reply: H::Pending {
                wait: WaitId(format!("w{TOKEN}")),
                retry_ms: 100,
            },
        };
        client.write_all(&packet(&f)).unwrap();
        serve(
            &mut child,
            &f.scratch,
            TOKEN,
            end(),
            Entry::capture().unwrap(),
            |_, _, watch| {
                watch.sleep_until(Instant::now()).unwrap();
                Ok(Finish::Ready(ready(&f), Box::new(reply.clone())))
            },
        )
        .unwrap();
        let body = transport::read_body(&mut client, transport::MAX_REPLY, end()).unwrap();
        let First::Ready {
            owner,
            op: Operation::Admit { engine: actual, .. },
            reply: received,
        } = forwarded(&f.scratch, TOKEN, &request, &body).unwrap()
        else {
            panic!()
        };
        assert_eq!(owner, ready(&f));
        assert_eq!(engine, actual);
        assert!(reply == received);
        assert!(forwarded(&f.scratch, &"ff".repeat(16), &request, &body).is_err());
        assert!(native::decode_reply(TOKEN, &request, &body).is_err());
        let mut bad = ready(&f);
        bad.lifecycle = Lifecycle::Starting;
        assert!(forward(&f.scratch, TOKEN, &request, bad, reply).is_err());
    }
    let pending = native::Reply::Hook {
        route: Route::Private,
        reply: H::Pending {
            wait: WaitId(format!("w{TOKEN}")),
            retry_ms: 50,
        },
    };
    assert!(forward(&f.scratch, TOKEN, &request, ready(&f), pending.clone()).is_err());
    assert!(native::encode_reply(TOKEN, &request, Ok(pending)).is_err());
}

#[test]
fn forwarding_checks_the_generation_and_original_answer_family() {
    let f = Fixture::new();
    let request = slow_request(&f);
    let answer = |g: &str, answer| native::Reply::Hook {
        route: Route::Engine("ca".repeat(16)),
        reply: H::Answer {
            report: None,
            generation: Some(Generation(format!("g{g}"))),
            answer,
        },
    };
    let valid = forward(
        &f.scratch,
        TOKEN,
        &request,
        ready(&f),
        answer(TOKEN, Answer::Silent),
    )
    .unwrap();
    for (from, to) in [
        (format!("g{TOKEN}"), format!("g{}", "cc".repeat(16))),
        ("ca".repeat(16), "ff".repeat(16)),
    ] {
        let tampered = String::from_utf8(valid[4..].to_vec())
            .unwrap()
            .replacen(&from, &to, 1);
        assert!(forwarded(&f.scratch, TOKEN, &request, tampered.as_bytes()).is_err());
    }
    assert!(
        forward(
            &f.scratch,
            TOKEN,
            &request,
            ready(&f),
            answer(TOKEN, Answer::Context("no".into()))
        )
        .is_err()
    );
    let (mut client, mut child) = streams();
    client.write_all(&packet(&f)).unwrap();
    serve(
        &mut child,
        &f.scratch,
        TOKEN,
        end(),
        Entry::capture().unwrap(),
        |r, _, _| {
            let local = native::Reply::Hook {
                route: Route::Private,
                reply: H::Miss,
            };
            Ok(Finish::Private(
                native::encode_reply(TOKEN, r, Ok(local)).unwrap(),
                None,
            ))
        },
    )
    .unwrap();
    let body = transport::read_body(&mut client, transport::MAX_REPLY, end()).unwrap();
    assert!(matches!(
        native::decode_reply(TOKEN, &request, &body),
        Ok(Ok(native::Reply::Hook {
            route: Route::Private,
            reply: H::Miss
        }))
    ));
}
