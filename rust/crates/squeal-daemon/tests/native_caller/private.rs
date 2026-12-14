//! The inherited child is this test binary with a single exact filter. Use
//! the real pair transport and codec, not the development refusal stub.
use super::*;
use rustix::process::{Pid, WaitOptions, waitpid};
use squeal_daemon::{
    VERSION,
    invocation::native::Error,
    socket::{native, pair::ENTRY},
};
use squeal_json::{array, object, to_string};
use std::{
    env,
    io::{self, Read, Write},
    os::{
        fd::AsFd,
        unix::{fs::symlink, net::UnixStream},
    },
    path::Path,
};

fn request(pipe: &mut UnixStream, scratch: &Scratch, nonce: &str) -> (Request, Instant) {
    let mut len = [0; 4];
    pipe.read_exact(&mut len).unwrap();
    let n = u32::from_be_bytes(len) as usize;
    assert!((1..=256 * 1024).contains(&n));
    let mut body = vec![0; n];
    pipe.read_exact(&mut body).unwrap();
    native::decode_request(scratch, nonce, &body).unwrap()
}

fn send(pipe: &mut UnixStream, nonce: &str, req: &Request, reply: Reply) {
    pipe.write_all(&native::encode_reply(nonce, req, Ok(reply)).unwrap())
        .unwrap();
}

fn offer() -> H {
    held(1, Answer::Wake("private".into()))
}
fn response(reply: H) -> Reply {
    Reply::Hook {
        route: Route::Private,
        reply,
    }
}
fn stamp() -> Stamp {
    Stamp {
        generation: generation(1),
        turn: 123,
        leave: None,
    }
}

#[test]
fn peer() {
    let args: Vec<_> = env::args().skip_while(|a| a != ENTRY).collect();
    if args.is_empty() {
        return;
    }
    let [_, anchor, clone, nonce, version] = &args[..] else {
        panic!()
    };
    let root = Path::new(anchor);
    let scratch = Scratch::open(root).unwrap();
    assert_eq!(clone, scratch.clone_id());
    assert_eq!(version, VERSION);
    let scenario = fs::read_to_string(root.join("scenario")).unwrap();
    let mut pipe = UnixStream::from(io::stdin().as_fd().try_clone_to_owned().unwrap());
    pipe.set_nonblocking(false).unwrap();
    pipe.set_read_timeout(Some(Duration::from_secs(3))).unwrap();
    let (first, end) = request(&mut pipe, &scratch, nonce);
    let Request::Native { settings, op, hook } = &first else {
        panic!()
    };
    assert!(settings.root == root && *hook == wait());
    assert!(settings.env == [("FIXTURE".into(), "test".into())].into());
    let mut starts = fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(root.join("starts"))
        .unwrap();
    writeln!(starts, "{} {nonce}", std::process::id()).unwrap();
    if *op == Operation::Preflight {
        send(
            &mut pipe,
            nonce,
            &first,
            Reply::Prelude {
                eligible: true,
                stamp: Some(stamp()),
            },
        );
        assert_eq!(pipe.read(&mut [0]).unwrap(), 0);
        if scenario == "bad-exit" {
            std::process::exit(7);
        }
        return;
    }
    assert!(
        *op == Operation::Admit {
            engine: None,
            prior: expected()
        }
    );
    match scenario.as_str() {
        "immediate" | "immediate-failed" => {
            send(&mut pipe, nonce, &first, response(unheld()));
            assert_eq!(pipe.read(&mut [0]).unwrap(), 0);
            if scenario == "immediate-failed" {
                std::process::exit(7);
            }
            return;
        }
        "eof" => return,
        "malformed" => return pipe.write_all(b"\0\0\0\x01?").unwrap(),
        "wrong-nonce" => return send(&mut pipe, &"ff".repeat(16), &first, response(offer())),
        "pending" => {
            let obj =
                object! {"native" => array!["admit", "private", pending(1).encode().unwrap()]};
            let data = to_string(&array![1, nonce, true, obj]);
            pipe.write_all(&(data.len() as u32).to_be_bytes()).unwrap();
            return pipe.write_all(data.as_bytes()).unwrap();
        }
        _ => send(&mut pipe, nonce, &first, response(offer())),
    }
    if scenario == "abandon" {
        assert_eq!(pipe.read(&mut [0]).unwrap(), 0);
        return;
    }
    let (control, vote_by) = request(&mut pipe, &scratch, nonce);
    assert_eq!(pipe.read(&mut [0]).unwrap(), 0);
    // Epoch conversion rounds each packet down to milliseconds.
    assert!(vote_by <= end + Duration::from_millis(2));
    let Request::Native {
        settings: s,
        op: o,
        hook: h,
    } = &control
    else {
        panic!()
    };
    let accepted = scenario != "negative";
    let (action, ack) = vote(accepted);
    assert!(s == settings && *o == Operation::PrivateVerdict && *h == Hook { action, ..wait() });
    fs::write(root.join("vote"), accepted.to_string()).unwrap();
    match scenario.as_str() {
        "lost-success" => (),
        "wrong-echo" => send(&mut pipe, nonce, &control, response(vote(false).1)),
        _ => send(&mut pipe, nonce, &control, response(ack)),
    }
}

fn setup(scenario: &str) -> (Fixture, Client) {
    let f = Fixture::new();
    let root = &f.settings.root;
    // Pass the pair arguments through without interpolating paths or changing
    // the environment. The extra exec selects just the fake peer in libtest.
    symlink(env::current_exe().unwrap(), root.join("suite")).unwrap();
    let mut c = f.client(Target::Absent);
    c.dev = root.join("dev");
    fs::write(
        &c.dev,
        "#!/bin/sh\nexec \"$2/suite\" --exact native_caller::private::peer -- \"$@\"\n",
    )
    .unwrap();
    fs::set_permissions(&c.dev, fs::Permissions::from_mode(0o700)).unwrap();
    fs::write(root.join("scenario"), scenario).unwrap();
    (f, c)
}

fn reaped(f: &Fixture, count: usize) {
    let starts = fs::read_to_string(f.settings.root.join("starts")).unwrap();
    assert_eq!(starts.lines().count(), count);
    let mut nonces = std::collections::HashSet::new();
    for line in starts.lines() {
        let (pid, nonce) = line.split_once(' ').unwrap();
        assert!(nonces.insert(nonce));
        let pid = Pid::from_raw(pid.parse().unwrap()).unwrap();
        assert_eq!(
            waitpid(Some(pid), WaitOptions::NOHANG).unwrap_err(),
            rustix::io::Errno::CHILD
        );
    }
}

#[test]
fn prelude_uses_fresh_nonces_and_requires_confirmed_exit_before_return() {
    let (f, mut c) = setup("preflight");
    for n in 1..=2 {
        let dev = c.dev.clone();
        let result = c
            .prelude(Operation::Preflight, wait(), &f.cancelled)
            .unwrap();
        assert!(result == (true, Some(stamp())));
        reaped(&f, n);
        c = f.client(Target::Absent);
        c.dev = dev;
    }
    fs::write(f.settings.root.join("scenario"), "bad-exit").unwrap();
    assert!(matches!(
        c.prelude(Operation::Preflight, wait(), &f.cancelled),
        Err(Error::Transport(_))
    ));
    reaped(&f, 3);
}

#[test]
fn rejects_eof_malformed_foreign_nonce_and_private_pending_without_fallback() {
    for scenario in ["eof", "malformed", "wrong-nonce", "pending"] {
        let (f, c) = setup(scenario);
        assert!(
            c.admit(None, expected(), wait(), &f.cancelled).is_err(),
            "{scenario}"
        );
        reaped(&f, 1);
    }
}

#[test]
fn same_child_verdict_once_even_if_the_success_is_lost() {
    for scenario in [
        "positive",
        "negative",
        "lost-success",
        "wrong-echo",
        "abandon",
        "drop",
    ] {
        let (f, c) = setup(scenario);
        let first = c.admit(None, expected(), wait(), &f.cancelled).unwrap();
        assert!(first.reply() == &offer() && first.route() == &Route::Private);
        let path = f.settings.root.join("vote");
        match scenario {
            "abandon" => first.finish().unwrap(),
            "drop" => drop(first),
            _ => {
                let accepted = scenario != "negative";
                let result = first.verdict(accepted, &f.cancelled);
                assert_eq!(fs::read_to_string(&path).unwrap(), accepted.to_string());
                if matches!(scenario, "wrong-echo" | "lost-success") {
                    assert!(result.is_err());
                } else {
                    assert_eq!(result, Ok(accepted));
                }
            }
        }
        reaped(&f, 1);
        assert_eq!(path.exists(), !matches!(scenario, "abandon" | "drop"));
    }
}

fn unheld() -> H {
    H::Answer {
        generation: Some(generation(1)),
        report: None,
        answer: Answer::Silent,
    }
}

#[test]
fn unheld_admission_is_reaped_before_output_and_cannot_vote() {
    for scenario in ["immediate", "immediate-failed"] {
        let (f, c) = setup(scenario);
        let first = c.admit(None, expected(), wait(), &f.cancelled);
        reaped(&f, 1);
        if scenario == "immediate" {
            let answer = first.unwrap();
            assert!(answer.reply() == &unheld());
            assert_eq!(answer.verdict(true, &f.cancelled), Err(Error::Invalid));
        } else {
            assert!(matches!(first, Err(Error::Transport(_))));
        }
    }
}
