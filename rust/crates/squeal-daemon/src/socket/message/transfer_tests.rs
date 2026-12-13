use super::transfer::*;
use super::*;
use crate::{
    observer_data::progress::MAX_PROGRESS,
    observer_proof::{Echo, Nonce, Opening},
    observer_time::{Domain, Evidence},
    socket::Settings,
};
use squeal_hooks::{Action, Event, Generation, Harness, Prepare};
use squeal_json::object;

const CLONE: &str = "0123456789abcdef";
const SERVER: &str = "0123456789abcdef0123456789abcdef";
const NOW: i64 = 10_000;

#[test]
fn malformed_finish_keeps_only_the_recognizable_nonce() {
    let nonce = "cd".repeat(32);
    for params in [
        array![&nonce, "not-hex", Value::Null],
        array![&nonce],
        array![&nonce, &nonce, "01", "extra"],
        array![&nonce, &nonce, ""],
        array![&nonce, &nonce, "a"],
        array![&nonce, &nonce, "0A"],
    ] {
        let body = array![1, VERSION, CLONE, SERVER, NOW + 1000, params];
        let bytes = transport::command(14, &body).unwrap();
        let frame = Frame::parse(&bytes, CLONE, SERVER, NOW).unwrap();
        assert!(frame.nonce() == Some(Nonce([0xcd; 32])));
        assert!(frame.decode().is_err());
        assert!(
            matches!(frame.incoming().unwrap(), Incoming(Err(Nonce(bytes))) if bytes == [0xcd; 32])
        );
    }
}

pub(super) fn open() -> Open {
    Open {
        settings: Settings {
            root: "/fixture".into(),
            home: "/home/.".into(),
            git: "/git".into(),
            node: "/node".into(),
            bundle: "/bundle".into(),
            env: [("A".into(), "β\"".into())].into(),
        },
        hook: Hook {
            harness: Harness::Antigravity,
            session: "session".into(),
            agent: "main".into(),
            action: Action::Prepare(Box::new(Prepare {
                generation: None,
                started_ms: NOW - 1,
                process: None,
                command: "sq".into(),
                skill: None,
                event: Event::StopSlow { guarded: false },
            })),
        },
        clock: Evidence {
            domain: Domain {
                boot: [3; 16],
                dev: 1,
                ino: 2,
            },
            origin_ns: 42,
            epoch_ms: NOW as u64,
            started_ms: NOW as u64 - 1,
        },
        secret: [0xab; 32],
        opening: Opening([0xcd; 32]),
    }
}

fn finish(size: usize) -> Message {
    Message::Finish(Finish {
        nonce: Nonce([0xab; 32]),
        secret: [0xcd; 32],
        progress: vec![0xde; size],
    })
}

fn encode(message: Message) -> io::Result<Vec<u8>> {
    message.encode(CLONE, SERVER, NOW, NOW + 2000)
}

fn parse(bytes: &[u8]) -> io::Result<Frame> {
    Frame::parse(bytes, CLONE, SERVER, NOW)
}

#[test]
fn literal_settings_and_clock_round_trip_only_for_original_main_slow() {
    let bytes = encode(Message::Open(Box::new(open()))).unwrap();
    assert_eq!(bytes[4], 13);
    let frame = parse(&bytes).unwrap();
    assert!(frame.nonce().is_none());
    assert_eq!(frame.expires, NOW + 2000);
    let Message::Open(o) = frame.decode().unwrap() else {
        panic!()
    };
    let expected = open();
    assert!(
        o.settings == expected.settings && o.clock == expected.clock && o.hook == expected.hook
    );
    assert!(o.secret == expected.secret && o.opening == expected.opening);
    let Value::Array(envelope) = transport::parse(&bytes[5..]).unwrap() else {
        panic!()
    };
    let fields = args(&envelope[5]).unwrap();
    assert!(settings::request(NATIVE, fields, false).is_err());
    for change in 0..6 {
        let mut o = open();
        let Action::Prepare(p) = &mut o.hook.action else {
            unreachable!()
        };
        match change {
            0 => p.event = Event::StopSlow { guarded: true },
            1 => p.event = Event::PostToolUse,
            2 => p.generation = Some(Generation(format!("g{SERVER}"))),
            3 => p.started_ms -= 1,
            4 => o.hook.agent = "child".into(),
            _ => o.settings.root = "relative".into(),
        }
        assert!(encode(Message::Open(Box::new(o))).is_err());
    }
}

#[test]
fn outer_frame_rejects_mismatches_before_exposing_any_nonce() {
    let bytes = encode(finish(2)).unwrap();
    assert_eq!(bytes[4], 14);
    assert!(Frame::parse(&bytes, "b123456789abcdef", SERVER, NOW).is_err());
    assert!(Frame::parse(&bytes, CLONE, &"0".repeat(32), NOW).is_err());
    for now in [NOW - 1, NOW + 2000, NOW + 2001] {
        assert!(Frame::parse(&bytes, CLONE, SERVER, now).is_err());
    }
    assert!(parse(&bytes[1..]).is_err());
    assert!(parse(&bytes[..bytes.len() - 1]).is_err());
    let mut tag = bytes.clone();
    tag[4] = 12;
    assert!(parse(&tag).is_err());
    let mut noncanonical = bytes.clone();
    noncanonical.push(b' ');
    noncanonical[..4].copy_from_slice(&((bytes.len() - 3) as u32).to_be_bytes());
    assert!(parse(&noncanonical).is_err());
    let mut wrong = bytes;
    wrong[6] = b'2';
    assert!(parse(&wrong).is_err());
}

#[test]
fn exact_full_open_frame_including_length_and_escaped_fields() {
    let padded = |n| {
        let mut o = open();
        o.settings.env.insert("B".into(), "x".repeat(n).into());
        encode(Message::Open(Box::new(o)))
    };
    let room = transport::MAX_REQUEST - padded(0).unwrap().len();
    let mut exact = padded(room).unwrap();
    assert_eq!(exact.len(), 256 * 1024);
    assert!(parse(&exact).unwrap().decode().is_ok());
    assert!(padded(room + 1).is_err());
    let pos = exact.iter().position(|&b| b == b'x').unwrap();
    exact.insert(pos, b'x');
    exact[..4].copy_from_slice(&((transport::MAX_REQUEST - 3) as u32).to_be_bytes());
    assert!(parse(&exact).is_err());
}

#[test]
fn progress_has_a_tighter_limit_than_the_full_finish_frame() {
    let bytes = encode(finish(MAX_PROGRESS)).unwrap();
    assert!(bytes.len() <= 256 * 1024);
    let frame = parse(&bytes).unwrap();
    let Message::Finish(f) = frame.decode().unwrap() else {
        panic!()
    };
    assert!(Some(f.nonce) == frame.nonce() && f.nonce == Nonce([0xab; 32]));
    assert!(f.secret == [0xcd; 32] && f.progress == vec![0xde; MAX_PROGRESS]);
    assert!(encode(finish(MAX_PROGRESS + 1)).is_err());
    assert!(encode(finish(0)).is_err());
    let params = array![
        "ab".repeat(32),
        "cd".repeat(32),
        "de".repeat(MAX_PROGRESS + 1)
    ];
    let body = array![1, VERSION, CLONE, SERVER, NOW + 1, params];
    let bytes = transport::command(14, &body).unwrap();
    let frame = parse(&bytes).unwrap();
    assert!(frame.nonce().is_some() && frame.decode().is_err());
}

#[test]
fn only_fixed_lower_hex_fields_and_exact_echo_objects() {
    let n = "ab".repeat(32);
    let d = "cd".repeat(32);
    let e = Echo {
        nonce: Nonce([0xab; 32]),
        opening: Opening([0xcd; 32]),
    };
    let decoded = read_echo(&echo(&e)).unwrap();
    assert!(decoded.nonce == e.nonce && decoded.opening == e.opening);
    for bad in [
        "AB".repeat(32),
        "ab".repeat(31),
        "ab".repeat(33),
        "zz".repeat(32),
    ] {
        assert!(read_echo(&object! {"echo"=>array![&bad,&d]}).is_err());
        assert!(read_echo(&object! {"echo"=>array![&n,&bad]}).is_err());
        let params = array![&bad, &d, "00"];
        let body = array![1, VERSION, CLONE, SERVER, NOW + 1, params];
        let frame = parse(&transport::command(14, &body).unwrap()).unwrap();
        assert!(frame.nonce().is_none() && frame.decode().is_err());
    }
    assert!(read_echo(&object! {"echo"=>array![&n,&d],"extra"=>0}).is_err());
    assert!(read_echo(&object! {"echo"=>array![&n,&d,0]}).is_err());
}

#[test]
fn finish_reply_is_a_native_slow_answer_on_the_expected_route_only() {
    use crate::socket::native::{Route, Stamp};
    use squeal_hooks::{Answer, Reply};
    let o = open();
    let stamp = Stamp {
        generation: Generation(format!("g{SERVER}")),
        turn: 1,
        leave: None,
    };
    let reply = Reply::Answer {
        generation: Some(stamp.generation.clone()),
        report: None,
        answer: Answer::Silent,
    };
    let observer = FinishReply {
        hook: &o.hook,
        route: &Route::Unbound,
        stamp: &stamp,
    };
    assert!(observer.encode(reply.clone()).is_err());
    let pending = Reply::Pending {
        wait: squeal_hooks::WaitId(format!("w{SERVER}")),
        retry_ms: 5,
    };
    let deferred = observer.encode(pending.clone()).unwrap();
    assert!(observer.decode(&deferred).unwrap() == pending);
    for route in [
        Route::Engine(SERVER.into()),
        Route::History(format!("h{SERVER}")),
    ] {
        let expected = FinishReply {
            hook: &o.hook,
            route: &route,
            stamp: &stamp,
        };
        assert!(expected.decode(&deferred).is_err());
        let value = expected.encode(reply.clone()).unwrap();
        assert!(expected.decode(&value).unwrap() == reply);
        for wrong in [
            Route::Engine("aa".repeat(16)),
            Route::History(format!("h{}", "aa".repeat(16))),
            Route::Private,
        ] {
            let other = FinishReply {
                route: &wrong,
                ..expected
            };
            assert!(other.decode(&value).is_err());
        }
        let mut other = stamp.clone();
        other.generation = Generation(format!("g{}", "ab".repeat(16)));
        assert!(
            FinishReply {
                stamp: &other,
                ..expected
            }
            .decode(&value)
            .is_err()
        );
        assert!(
            expected
                .decode(&echo(&Echo {
                    nonce: Nonce([0; 32]),
                    opening: o.opening
                }))
                .is_err()
        );
    }
}

#[test]
fn open_rejects_bad_clock_width_expiry_and_binary_fields() {
    let o = open();
    let h = o.hook.encode().unwrap();
    let clock = crate::observer_data::clock::clock_bytes(o.clock).unwrap();
    let c = squeal_keys::digest::hex(&clock);
    let s = "ab".repeat(32);
    for tail in [
        array![h.clone(), &c[2..], &s, &s],
        array![h.clone(), "00".repeat(64), &s, &s],
        array![h.clone(), &c, s.to_uppercase(), &s],
        array![h.clone(), &c, &s, &s[2..]],
        array![h, &c, &s, &s, 0],
    ] {
        let params = o.settings.params(tail).unwrap();
        let body = array![1, VERSION, CLONE, SERVER, NOW + 1, params];
        let frame = parse(&transport::command(13, &body).unwrap()).unwrap();
        assert!(frame.nonce().is_none() && frame.decode().is_err());
    }
}
