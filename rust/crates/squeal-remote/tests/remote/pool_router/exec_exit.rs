use super::{cloud::*, *};
use squeal_json::JsString;
use squeal_remote::{
    connect::Result,
    exec_host::{ExecBeginOutcome, ExecLanes, Reached},
    settings::WhenLost,
};
use std::{
    sync::{
        MutexGuard,
        atomic::{AtomicBool, Ordering},
    },
    thread,
};

// Signal at the actual entry, after reach, rather than racing the busy token.
struct Observed {
    share: Arc<SharedMachine>,
    queued: AtomicBool,
}
impl MachineShare for Observed {
    fn reach(&self) -> Result<Reached> {
        self.share.reach()
    }
    fn refresh_git(&self) -> Result<()> {
        self.share.refresh_git()
    }
    fn serial(&self) -> Result<MutexGuard<'_, ()>> {
        self.queued.store(true, Ordering::Release);
        self.share.serial()
    }
    fn exec_busy(&self, token: &JsString) {
        self.share.exec_busy(token)
    }
    fn exec_idle(&self, token: &JsString) {
        self.share.exec_idle(token)
    }
    fn exec_tokens(&self) -> Vec<JsString> {
        self.share.exec_tokens()
    }
}

#[test]
fn queued_begin_never_opens_after_exit_starts() {
    let dir = tempfile::tempdir().unwrap();
    let share = start(managed(dir.path(), "a"));
    share.reach().unwrap();
    let observed = Arc::new(Observed {
        share: share.clone(),
        queued: AtomicBool::new(false),
    });
    let opened = Arc::new(AtomicBool::new(false));
    let sentinel = opened.clone();
    let lanes = ExecLanes::new(
        observed.clone(),
        None,
        || WhenLost::NotRun,
        move |_| {
            sentinel.store(true, Ordering::Release);
            Err("unexpected open".into())
        },
        Arc::new(|_| {}),
    );
    thread::scope(|scope| {
        let guard = share.serial().unwrap();
        let begin = scope.spawn(|| lanes.begin("queued").unwrap());
        until(|| observed.queued.load(Ordering::Acquire));
        let exit = scope.spawn(|| share.release().unwrap());
        until(|| share.ending());
        drop(guard);
        let result = begin.join().unwrap();
        exit.join().unwrap();
        assert!(!opened.load(Ordering::Acquire));
        assert!(
            matches!(result, ExecBeginOutcome::Refused(why) if why == "remote lane cannot take the command: the daemon's exit released the remote machine")
        );
        assert!(share.exec_tokens().is_empty());
    });
}

#[test]
fn release_drains_an_open_already_inside_serial() {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let share = start(managed(d, "a"));
    let root = d.to_owned();
    let lanes = ExecLanes::new(
        share.clone(),
        None,
        || WhenLost::NotRun,
        move |_| {
            flag(&root, "inside");
            until(|| root.join("resume").exists());
            assert!(!calls(&root).contains("daemon-exit"));
            Err("open finished".into())
        },
        Arc::new(|_| {}),
    );
    thread::scope(|scope| {
        let begin = scope.spawn(|| lanes.begin("running").unwrap());
        until(|| d.join("inside").exists());
        let exit = scope.spawn(|| share.release().unwrap());
        until(|| share.ending());
        assert!(!exit.is_finished());
        flag(d, "resume");
        assert!(
            matches!(begin.join().unwrap(), ExecBeginOutcome::Refused(why) if why == "remote lane cannot take the command: open finished")
        );
        exit.join().unwrap();
    });
    assert!(calls(d).contains("daemon-exit"));
}
