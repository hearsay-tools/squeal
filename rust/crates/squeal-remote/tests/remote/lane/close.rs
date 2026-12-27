//! 032-476. Retiring a retained, idle session is not a new RPC failure.
use super::{peer::*, real::*, *};
use squeal_json::Value;
use squeal_remote::{
    connect::{Error, Result},
    lane::*,
    summary::LaneState,
};
use squeal_wire::Method;
use std::{
    fs,
    sync::{Mutex, mpsc},
};

struct HereFails;
impl Adapter for HereFails {
    fn call(&self, _: Method, _: Vec<Value>) -> Result<Value> {
        panic!("unexpected local call")
    }
    fn run(&self, _: &[Value], _: &RunRequest) -> Result<Value> {
        panic!("unexpected local run")
    }
    fn close(&self) -> Result<()> {
        Err("local teardown failed".into())
    }
}

fn after_loss(action: &str, block: bool, local_error: bool) -> Result<()> {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let (observed, loss) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let mut o = peer_logged(
        &env,
        &format!(
            r#"
 if(m==='coreEnvironment'){{
    const timer=setInterval(()=>{{
      if(!fs.existsSync('lose'))return;
      clearInterval(timer); {action}
    }},10);
 }}"#
        ),
        Arc::new(move |line| {
            if line.to_string().contains("a new one starts") {
                observed.send(()).unwrap();
                if block {
                    wait.lock()
                        .unwrap()
                        .recv_timeout(Duration::from_secs(5))
                        .unwrap();
                }
            }
        }),
    );
    if local_error {
        o.here = Arc::new(HereFails);
    }
    let lane = Lane::new(o);
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    fs::write(env.home().join("lose"), "").unwrap();
    loss.recv_timeout(Duration::from_secs(3)).unwrap();
    let result = lane.close();
    if block {
        release.send(()).unwrap();
    }
    assert!(!env.home().join("closed").exists());
    result
}

#[test]
fn earlier_child_exit_does_not_fail_retirement() {
    after_loss("process.exit(255)", false, false).unwrap();
}

#[test]
fn earlier_child_exit_cannot_hide_local_failure() {
    assert_eq!(
        after_loss("process.exit(255)", false, true),
        Err("local teardown failed".into())
    );
}

#[test]
fn earlier_child_exit_still_requires_pump_completion() {
    assert!(matches!(
        after_loss("process.exit(255)", true, false),
        Err(Error::Lost {
            timed_out: true,
            ..
        })
    ));
}

#[test]
fn eof_without_exit_is_not_enough() {
    // Node on macOS crashes at the end of its input if something of its own got
    // the number 1, so take it.
    let eof = "fs.closeSync(1); fs.openSync('/dev/null'); setInterval(()=>{},1000)";
    let e = after_loss(eof, false, false).unwrap_err();
    assert!(e.to_string().contains("closed its pipes"), "{e}");
}

fn during_close(action: &str) -> Error {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let lane = Lane::new(peer(&env, &format!("if(m==='close'){{{action}}}")));
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    lane.close().unwrap_err()
}

#[test]
fn live_close_preserves_rejection_exit_and_timeout() {
    assert_eq!(
        during_close("return reject('refused')"),
        Error::Rejected("refused".into())
    );
    assert!(
        during_close("process.exit(255)")
            .to_string()
            .contains("code 255")
    );
    assert!(matches!(
        during_close("return"),
        Error::Lost {
            timed_out: true,
            ..
        }
    ));
}

#[test]
fn a_lost_call_still_in_flight_is_not_idle() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let (observed, loss) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    let lane = Lane::new(peer_logged(
        &env,
        "if(m==='testFiles') process.exit(255)",
        Arc::new(move |line| {
            if line.to_string().contains("a new one starts") {
                observed.send(()).unwrap();
                wait.lock()
                    .unwrap()
                    .recv_timeout(Duration::from_secs(5))
                    .unwrap();
            }
        }),
    ));
    assert_eq!(lane.first_connect().state, LaneState::Ready);
    std::thread::scope(|scope| {
        let plan = scope.spawn(|| lane.plan(Method::TestFiles, vec![]));
        loss.recv_timeout(Duration::from_secs(3)).unwrap();
        // The pump owns the outstanding reply until the callback returns.
        assert_close_failure(&lane, release);
        assert!(plan.join().unwrap().is_err());
    });
}

#[test]
fn a_cached_close_failure_during_comparison_stays_fatal() {
    let d = tempfile::tempdir().unwrap();
    let env = setup(d.path());
    let mut o = peer(
        &env,
        "if(m==='coreEnvironment')return reject('comparison failed'); if(m==='close')process.exit(255)",
    );
    let (observed, down) = mpsc::channel();
    let (release, wait) = mpsc::channel();
    let wait = Mutex::new(wait);
    // `down` logs after the failed close but before clearing the comparing session.
    o.log = Arc::new(move |line| {
        if line.contains("comparison failed") {
            observed.send(()).unwrap();
            wait.lock()
                .unwrap()
                .recv_timeout(Duration::from_secs(5))
                .unwrap();
        }
    });
    let lane = Lane::new(o);
    down.recv_timeout(Duration::from_secs(3)).unwrap();
    assert_close_failure(&lane, release);
}

fn assert_close_failure(lane: &Lane, release: mpsc::Sender<()>) {
    std::thread::scope(|scope| {
        let close = scope.spawn(|| lane.close());
        let start = std::time::Instant::now();
        while lane.report().state != LaneState::NotConnected {
            assert!(start.elapsed() < Duration::from_secs(2));
            std::thread::sleep(Duration::from_millis(1));
        }
        release.send(()).unwrap();
        let error = close.join().unwrap().unwrap_err();
        assert!(error.to_string().contains("code 255"), "{error}");
    });
}
