use super::*;
use std::os::unix::process::ExitStatusExt;

fn ended() -> Channel {
    let (end, done) = mpsc::channel();
    end.send(()).unwrap();
    Channel {
        next: AtomicI64::new(1),
        send: None,
        done: Mutex::new(done),
        state: Arc::new(State {
            runner: HostRunner::Vitest,
            on_loss: Mutex::default(),
            lost: OnceLock::new(),
            values: Mutex::default(),
            exit: Arc::default(),
            abandoned: AtomicBool::default(),
        }),
        deadlines: Deadlines::default(),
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
