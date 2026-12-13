//! The test executable doubles as a controlled peer (the pair token is a test
//! name filter). Never expose a delay, a verdict or a success in the dev stub.
use super::*;
use rustix::process::{Pid, WaitOptions, waitpid};
use socket::{
    native::{self, Route},
    pair::{self, Pair, slow::First},
};
use squeal_daemon::VERSION;
use squeal_hooks::{Answer, Generation, Reply as H, ReportId, WaitId};
use squeal_json::{array, object};
use std::{
    env, fs,
    io::{self, Read, Write},
    os::{fd::AsFd, unix::net::UnixStream},
    sync::atomic::Ordering,
    thread,
};

fn body(pipe: &mut UnixStream) -> Vec<u8> {
    let mut header = [0; 4];
    pipe.read_exact(&mut header).unwrap();
    let len = u32::from_be_bytes(header) as usize;
    assert!(len <= 256 * 1024);
    let mut packet = vec![0; len];
    pipe.read_exact(&mut packet).unwrap();
    packet
}

#[test]
fn observer_child_abcdabcdabcdabcdabcdabcdabcdabcd() {
    let args: Vec<_> = env::args().skip(1).collect();
    if !matches!(
        args.first().map(String::as_str),
        Some(slow::ENTRY | pair::ENTRY)
    ) {
        return;
    }
    let root = Path::new(&args[1]);
    let scratch = Scratch::open(root).unwrap();
    let mut pipe = UnixStream::from(io::stdin().as_fd().try_clone_to_owned().unwrap());
    pipe.set_nonblocking(false).unwrap();
    pipe.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    let (request, _) = native::decode_request(&scratch, TOKEN, &body(&mut pipe)).unwrap();
    let scenario = fs::read_to_string(root.join("case")).unwrap();
    fs::write(root.join("pid"), std::process::id().to_string()).unwrap();
    if scenario == "death" {
        std::process::exit(19);
    }
    if scenario == "stall" || scenario == "cancel" {
        assert_eq!(pipe.read(&mut [0]).unwrap(), 0);
        return;
    }
    if scenario == "forward" {
        let Request::Native { op, hook, .. } = &request else {
            unreachable!()
        };
        let reply = native::Reply::Hook {
            route: Route::History(format!("h{TOKEN}")),
            reply: H::Pending {
                wait: WaitId(format!("w{TOKEN}")),
                retry_ms: 50,
            },
        };
        let data = reply.encode(op, hook).unwrap();
        let ready = array![
            1,
            TOKEN,
            VERSION,
            scratch.clone_id(),
            "fe".repeat(16),
            None::<String>,
            data
        ];
        let text = squeal_json::to_string(&object! {"ready"=>ready});
        pipe.write_all(&(text.len() as u32).to_be_bytes()).unwrap();
        pipe.write_all(text.as_bytes()).unwrap();
        assert_eq!(pipe.read(&mut [0]).unwrap(), 0);
        return;
    }
    let report = ReportId(format!("r{TOKEN}"));
    let vote = scenario == "vote";
    let reply = native::Reply::Hook {
        route: Route::Private,
        reply: H::Answer {
            report: vote.then_some(report.clone()),
            generation: Some(Generation(format!("g{TOKEN}"))),
            answer: Answer::Block("hold".into()),
        },
    };
    let packet = native::encode_reply(TOKEN, &request, Ok(reply)).unwrap();
    if vote {
        thread::sleep(Duration::from_millis(2050));
    }
    pipe.write_all(&packet).unwrap();
    if scenario == "extra" {
        pipe.write_all(&packet).unwrap();
    }
    if scenario == "nonzero" {
        std::process::exit(20);
    }
    if vote {
        let (request, _) = native::decode_request(&scratch, TOKEN, &body(&mut pipe)).unwrap();
        assert!(matches!(
            &request,
            Request::Native {
                op: Operation::PrivateVerdict,
                ..
            }
        ));
        assert_eq!(pipe.read(&mut [0]).unwrap(), 0);
        let ack = native::Reply::Hook {
            route: Route::Private,
            reply: H::Verdict {
                report,
                accepted: true,
            },
        };
        pipe.write_all(&native::encode_reply(TOKEN, &request, Ok(ack)).unwrap())
            .unwrap();
    }
}

fn reaped(root: &Path) {
    let pid = fs::read_to_string(root.join("pid"))
        .unwrap()
        .parse()
        .unwrap();
    let pid = Pid::from_raw(pid).unwrap();
    assert_eq!(
        waitpid(Some(pid), WaitOptions::NOHANG).unwrap_err(),
        rustix::io::Errno::CHILD
    );
}

fn run(f: &Fixture, name: &str, cancelled: &AtomicBool) -> io::Result<Result<First, Refusal>> {
    fs::write(f.settings.root.join("case"), name).unwrap();
    slow::start(
        &env::current_exe().unwrap(),
        &f.scratch,
        &f.settings.root,
        TOKEN,
        &slow_request(f),
        Instant::now() + Duration::from_secs(6),
        cancelled,
    )
}

#[test]
fn death_trailing_reply_or_failed_exit_cannot_confirm_and_always_reap() {
    for name in ["death", "extra", "nonzero"] {
        let f = Fixture::new();
        assert!(run(&f, name, &AtomicBool::new(false)).is_err(), "{name}");
        reaped(&f.settings.root);
    }
}

#[test]
fn cancellation_stops_a_blocked_receive_and_reaps_the_direct_child() {
    let f = Fixture::new();
    let cancelled = AtomicBool::new(true);
    let attempt = run(&f, "cancel", &cancelled);
    assert!(matches!(attempt, Err(e) if e.kind() == io::ErrorKind::Interrupted));
    assert!(!f.settings.root.join("pid").exists());
    cancelled.store(false, Ordering::Release);
    thread::scope(|s| {
        let parent = s.spawn(|| run(&f, "cancel", &cancelled));
        let by = Instant::now() + Duration::from_secs(2);
        while !f.settings.root.join("pid").exists() {
            assert!(Instant::now() < by);
            thread::sleep(Duration::from_millis(1));
        }
        cancelled.store(true, Ordering::Release);
        assert!(matches!(parent.join().unwrap(), Err(e) if e.kind() == io::ErrorKind::Interrupted));
    });
    reaped(&f.settings.root);
}

#[test]
fn forwarded_pending_reaps_without_sending_any_control() {
    let f = Fixture::new();
    let First::Ready { owner, op, reply } = run(&f, "forward", &AtomicBool::new(false))
        .unwrap()
        .unwrap()
    else {
        panic!()
    };
    assert_eq!(owner.incarnation, "fe".repeat(16));
    assert!(matches!(op, Operation::Admit { engine: None, .. }));
    let native::Reply::Hook {
        route: Route::History(id),
        reply: H::Pending { .. },
    } = reply
    else {
        panic!("lost forwarded wait");
    };
    assert_eq!(id, format!("h{TOKEN}"));
    reaped(&f.settings.root);
}

#[test]
fn ordinary_pair_cannot_borrow_the_slow_wait_budget() {
    let f = Fixture::new();
    fs::write(f.settings.root.join("case"), "stall").unwrap();
    let by = Instant::now() + Duration::from_secs(10);
    let packet = native::encode_request(&f.scratch, TOKEN, &slow_request(&f), by).unwrap();
    let result = Pair::start(
        &env::current_exe().unwrap(),
        &f.scratch,
        &f.settings.root,
        TOKEN,
        &packet,
        by,
    );
    assert!(matches!(result, Err(e) if e.kind() == io::ErrorKind::TimedOut));
    reaped(&f.settings.root);
}

#[test]
fn only_the_local_held_answer_keeps_the_same_child_for_one_vote() {
    let f = Fixture::new();
    let First::Private {
        reply: H::Answer {
            report: Some(report),
            ..
        },
        held: Some((pair, end)),
    } = run(&f, "vote", &AtomicBool::new(false)).unwrap().unwrap()
    else {
        panic!()
    };
    assert!(end <= Instant::now() + Duration::from_secs(2));
    let mut vote = slow_request(&f);
    let Request::Native { op, hook, .. } = &mut vote else {
        unreachable!()
    };
    *op = Operation::PrivateVerdict;
    hook.action = Action::Verdict {
        report,
        accepted: true,
    };
    let packet = native::encode_request(&f.scratch, TOKEN, &vote, end).unwrap();
    let ack = pair.verdict(&packet).unwrap();
    assert!(matches!(
        native::decode_reply(TOKEN, &vote, &ack),
        Ok(Ok(native::Reply::Hook {
            route: Route::Private,
            reply: H::Verdict { accepted: true, .. }
        }))
    ));
    reaped(&f.settings.root);
}
