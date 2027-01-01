use super::*;
use rustix::process::{Pid, WaitId, WaitIdOptions, waitid};
use std::{
    os::unix::process::ExitStatusExt,
    process::{Command, Stdio},
};

fn ended() -> Channel {
    let (end, done) = mpsc::channel();
    end.send(()).unwrap();
    Channel {
        next: AtomicI64::new(1),
        send: None,
        done: Mutex::new(done),
        state: Arc::new(State::new(HostRunner::Vitest, Arc::default()).unwrap().0),
        deadlines: Deadlines::default(),
        open_calls: Default::default(),
    }
}

#[test]
fn a_later_exit_cannot_upgrade_a_timeout() {
    let mut channel = ended();
    let timeout = Error::Lost {
        reason: "no reply".into(),
        timed_out: true,
    };
    channel.state.lose(timeout.clone());
    channel
        .state
        .record_loss(Error::lost("exit"), Some(ExitStatus::from_raw(0)));
    assert_eq!(channel.retire(Instant::now()), Err(timeout));
}

#[test]
fn only_an_earlier_exit_qualifies_and_completion_cannot_be_reused() {
    let mut channel = ended();
    let exit = Error::lost("exit");
    channel
        .state
        .record_loss(exit.clone(), Some(ExitStatus::from_raw(0)));
    let at = channel.state.lost.get().unwrap().exited_at.unwrap();
    assert_eq!(channel.retire(at), Err(exit));
    // Even with a later boundary, a failed close has already used up `done`.
    assert!(channel.retire(at + Duration::from_secs(1)).is_err());
}

/// 032-1297. The pump finds the exit in its sleep, and then drains the pipes for
/// 200 ms. The caller gave up 100 ms after its limit, and called it a timeout.
#[test]
fn an_exit_right_before_the_limit_is_no_timeout() {
    let mut command = Command::new("sh");
    command.args(["-c", "sleep 3 & exit 7"]);
    let command = command.stdin(Stdio::piped()).stdout(Stdio::piped());
    let child = SshChild::spawn(command.stderr(Stdio::piped())).unwrap();
    let pid = Pid::from_raw(child.id() as i32).unwrap();
    let mut channel = ended();
    let (state, wake) = State::new(HostRunner::Vitest, Arc::default()).unwrap();
    channel.state = Arc::new(state);
    let (send, recv) = mpsc::channel();
    channel.send = Some(send.clone());
    // Without taking the status from the pump.
    let gone = WaitIdOptions::EXITED | WaitIdOptions::NOWAIT;
    waitid(WaitId::Pid(pid), gone).unwrap();
    let call = channel.submit(Method::Environment, vec![], 60, false);
    let shared = channel.state.clone();
    let force = Force {
        hook: Arc::new(|_, _, _| ()),
        send,
    };
    let limits = Deadlines::default();
    thread::spawn(move || pump(child, recv, wake, shared, limits, Arc::new(|_| ()), force));
    let Err(Error::Lost { reason, timed_out }) = call.unwrap().wait() else {
        panic!()
    };
    assert!(!timed_out, "{reason}");
    assert!(reason.to_string().contains("exited (code 7)"), "{reason}");
}
