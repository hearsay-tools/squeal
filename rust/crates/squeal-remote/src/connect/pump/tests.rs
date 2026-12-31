use super::*;
use rustix::process::{WaitId, WaitIdOptions, waitid};
use std::{process::Command, sync::atomic::AtomicI64, thread};

/// A guest that is this shell script, and the pump on a thread of its own.
/// It gives back how often it looked.
struct Guest {
    send: mpsc::Sender<Outgoing>,
    state: Arc<State>,
    pid: u32,
    pump: thread::JoinHandle<usize>,
}
fn guest(script: &str) -> Guest {
    let mut command = Command::new("sh");
    command.args(["-c", script]);
    let (send, recv) = mpsc::channel();
    let (state, wake) = State::new(squeal_wire::HostRunner::Vitest, Arc::default()).unwrap();
    let state = Arc::new(state);
    let force = Force {
        hook: Arc::new(|_, _, _| ()),
        send: send.clone(),
    };
    let child = SshChild::spawn(command.stdin(piped()).stdout(piped()).stderr(piped())).unwrap();
    let (shared, pid) = (state.clone(), child.id());
    let pump = thread::spawn(move || {
        pump(
            child,
            recv,
            wake,
            shared,
            Deadlines::default(),
            Arc::new(|_| ()),
            force,
        );
        TURNS.get()
    });
    Guest {
        send,
        state,
        pid,
        pump,
    }
}
fn piped() -> std::process::Stdio {
    std::process::Stdio::piped()
}
fn call(method: Method) -> (Outgoing, mpsc::Receiver<Result<squeal_json::Value>>) {
    bounded(method, Duration::from_secs(60))
}
fn bounded(
    method: Method,
    bound: Duration,
) -> (Outgoing, mpsc::Receiver<Result<squeal_json::Value>>) {
    static ID: AtomicI64 = AtomicI64::new(1);
    let id = ID.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let (answer, reply) = mpsc::channel();
    let now = Instant::now();
    let pending = Pending {
        method,
        answer,
        started: now,
        bound,
        last_alive: now,
        last_progress: now,
        idle: false,
    };
    let line = encode_line(Message::Request {
        id,
        method,
        args: vec![],
    })
    .unwrap();
    let pending = Some((id, pending));
    (Outgoing { line, pending }, reply)
}

/// 032-1285: it looked every 3 ms while a run was out, and every 15 ms else.
#[test]
fn a_guest_that_says_nothing_wakes_the_pump_a_few_times_a_second() {
    for busy in [true, false] {
        let guest = guest("sleep 1");
        let (run, reply) = call(Method::Run);
        if busy {
            guest.send.send(run).unwrap();
        }
        let turns = guest.pump.join().unwrap();
        assert!(guest.state.lost().is_some());
        assert!(turns <= 25, "{turns} turns in a second, busy: {busy}");
        drop(reply);
    }
}

/// Each call meets a pump that sleeps, or is about to.
#[test]
fn a_call_ends_the_sleep_at_once() {
    let answer = r#"while read -r line; do id=${line#*'"id":'}; id=${id%%[!0-9]*};"#;
    let reply = encode_line(Message::Reply {
        id: 77,
        result: Ok(squeal_json::Value::Null),
    });
    let reply = reply.unwrap().replace("77", "'$id'");
    let script = format!("{answer} printf '%s\n' '{}'; done", reply.trim_end());
    let guest = guest(&script);
    let start = Instant::now();
    for n in 0..200 {
        let (item, reply) = call(Method::Environment);
        guest.send.send(item).unwrap();
        guest.state.knock();
        let answer = reply.recv_timeout(Duration::from_secs(20));
        assert_eq!(answer.unwrap().unwrap(), squeal_json::Value::Null, "{n}");
    }
    // At the end of the sleep only, they would take 50 s.
    assert!(start.elapsed() < Duration::from_secs(10));
    guest.state.lose(Error::lost("enough"));
    let start = Instant::now();
    guest.pump.join().unwrap();
    assert!(start.elapsed() < Duration::from_millis(200));
}

#[test]
fn a_deadline_ends_the_sleep() {
    let guest = guest("sleep 5");
    let (item, _reply) = bounded(Method::Environment, Duration::from_millis(60));
    let start = Instant::now();
    guest.send.send(item).unwrap();
    guest.state.knock();
    guest.pump.join().unwrap();
    assert!(start.elapsed() < Duration::from_millis(200));
    let timed_out = matches!(
        guest.state.lost(),
        Some(Error::Lost {
            timed_out: true,
            ..
        })
    );
    assert!(timed_out);
}

/// Nothing becomes readable then: a shared master may have inherited them.
#[test]
fn an_exit_that_leaves_the_pipes_open_is_found() {
    let guest = guest("sleep 3 & exit 7");
    let start = Instant::now();
    guest.pump.join().unwrap();
    assert!(start.elapsed() < Duration::from_secs(2));
    let lost = guest.state.lost().unwrap().to_string();
    assert!(lost.contains("exited (code 7)"), "{lost}");
}

/// The exit is found by the same look as the end of the time. The lane tries
/// again after an exit, and not after a timeout.
#[test]
fn a_guest_that_has_ended_did_not_run_out_of_time() {
    let guest = guest("sleep 3 & exit 7");
    let pid = rustix::process::Pid::from_raw(guest.pid as i32).unwrap();
    // Without taking the status from the pump.
    let ended = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
    waitid(WaitId::Pid(pid), ended).unwrap();
    let (item, reply) = bounded(Method::Environment, Duration::ZERO);
    guest.send.send(item).unwrap();
    guest.state.knock();
    guest.pump.join().unwrap();
    drop(reply);
    let Some(Error::Lost { reason, timed_out }) = guest.state.lost() else {
        panic!()
    };
    assert!(!timed_out, "{reason}");
    assert!(reason.to_string().contains("exited (code 7)"), "{reason}");
}

/// A deadline that passes meanwhile ends nothing any more, nor the sleep.
#[test]
fn a_call_that_is_late_after_the_end_of_the_output_does_not_spin() {
    let guest = guest("read -r line; exec >&-; exec sleep 3");
    let (item, reply) = bounded(Method::Environment, Duration::from_millis(60));
    guest.send.send(item).unwrap();
    guest.state.knock();
    let turns = guest.pump.join().unwrap();
    assert!(turns <= 100, "{turns} turns in 200 ms");
    drop(reply);
}
