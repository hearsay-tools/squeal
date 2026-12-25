//! 032-547: `--wait` can be longer than the cap of one request.
use super::*;
use squeal_daemon::launch::ServerGuard;
use squeal_daemon::socket::Refusal;
use std::fs;
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering::SeqCst},
};

const CAP: Duration = Duration::from_millis(200);

/// Answers nothing before `from`, as a daemon does while it lists.
pub(super) struct Listing {
    from: Instant,
    pub reads: AtomicUsize,
    runs: AtomicUsize,
}
impl socket::Handler for Listing {
    fn handle(&self, request: Request, end: Instant) -> socket::Reply {
        match request {
            Request::Refresh { .. } | Request::Status { .. } => &self.reads,
            _ => &self.runs,
        }
        .fetch_add(1, SeqCst);
        thread::sleep(self.from.min(end).saturating_duration_since(Instant::now()));
        if self.from > end {
            return Err(Refusal::Unavailable);
        }
        Ok(object! {"observation"=>object! {"revision"=>1}})
    }
}

/// Runs `ask` against a daemon that lists for `listing`, with `wait` to spare.
pub(super) fn with(listing: Duration, wait: Duration, ask: impl FnOnce(&Live)) -> Arc<Listing> {
    let tmp = tempfile::tempdir_in(fs::canonicalize("/tmp").unwrap()).unwrap();
    let (root, run) = (tmp.path().join("repo"), tmp.path().join("run"));
    fs::create_dir(&run).unwrap();
    let common = root.join(".git");
    for dir in ["objects", "refs", "squeal"] {
        fs::create_dir_all(common.join(dir)).unwrap();
    }
    fs::write(common.join("HEAD"), "ref: refs/heads/main\n").unwrap();
    for name in [
        "store.sqlite",
        "code.sqlite",
        "lint.sqlite",
        "daemon-launch.lock",
        "daemon-lifetime.lock",
    ] {
        fs::write(common.join("squeal").join(name), []).unwrap();
    }
    let scratch = Scratch::open_live_in(&root, Some(run.clone())).unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let start = Instant::now();
    let daemon = Arc::new(Listing {
        from: start + listing,
        reads: AtomicUsize::new(0),
        runs: AtomicUsize::new(0),
    });
    let server = socket::Server::bind(&scratch, guard.lifetime_file(), daemon.clone()).unwrap();
    server.ready();
    let layout = Scratch::open_live_in(&root, Some(run)).unwrap();
    let end = start + wait;
    let owner = socket::ping(&layout, end).unwrap();
    ask(&Live {
        layout,
        owner,
        root,
        ours: false,
        registration: "a".repeat(32),
        end,
        cap: CAP,
    });
    server.close().unwrap();
    daemon
}

#[test]
fn a_read_is_asked_again_until_the_listing_ends() {
    let daemon = with(CAP * 5 / 2, CAP * 25, |live| {
        assert_eq!(
            live.snapshot(true, false).unwrap()["observation"]["revision"],
            1
        );
    });
    // About three. A slow computer makes more or fewer.
    assert!(daemon.reads.load(SeqCst) >= 2);
}

#[test]
fn a_read_past_the_wait_names_the_deadline() {
    let start = Instant::now();
    let daemon = with(CAP * 50, CAP * 5 / 2, |live| {
        let error = live.snapshot(true, false).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut, "{error}");
    });
    assert!(start.elapsed() < CAP * 25);
    assert!(daemon.reads.load(SeqCst) >= 2);
}

/// A run that was asked for may still start. A second request could start it twice.
#[test]
fn a_run_is_never_asked_for_twice() {
    let daemon = with(CAP * 5 / 2, CAP * 25, |live| {
        let file = TestFileRef {
            project: "app".into(),
            path: "x.test.mjs".into(),
        };
        let error = live.queue(&[file]).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::TimedOut, "{error}");
    });
    assert_eq!(daemon.runs.load(SeqCst), 1);
}
