//! 032-592: another process holds a store's write lock while the daemon
//! starts: `squeal hold`, a stable beside it, a backup. The start waits.
use super::*;
use rusqlite::TransactionBehavior::Immediate;
use squeal_daemon::socket::Lifecycle;
use std::{process::Child, sync::mpsc, thread};

/// Far longer than the retries of a serving daemon's writer (63 ms).
const HELD: Duration = Duration::from_millis(400);

/// Another connection that writes to `store` until this is dropped.
pub(super) struct Writing(Option<mpsc::Sender<()>>, Option<thread::JoinHandle<()>>);
impl Writing {
    pub(super) fn to(r: &Repo, store: &str) -> Self {
        let path = r.dir.join(store);
        let (locked, wait) = mpsc::channel();
        let (release, released) = mpsc::channel();
        let thread = thread::spawn(move || {
            let mut db = Connection::open(path).unwrap();
            db.busy_timeout(Duration::from_secs(5)).unwrap();
            let tx = db.transaction_with_behavior(Immediate).unwrap();
            locked.send(()).unwrap();
            let _ = released.recv();
            // The clone may be gone.
            let _ = tx.commit();
        });
        wait.recv().unwrap();
        Self(Some(release), Some(thread))
    }
    /// Runs `during` and ends the write meanwhile.
    pub(super) fn a_moment(self, during: impl FnOnce()) {
        thread::scope(|s| {
            s.spawn(|| {
                thread::sleep(HELD);
                drop(self)
            });
            during();
        });
    }
}
impl Drop for Writing {
    fn drop(&mut self) {
        self.0.take();
        self.1.take().unwrap().join().unwrap();
    }
}

fn stopped() -> Repo {
    let r = Repo::new();
    r.run(&["start"], 0);
    r.run(&["stop"], 0);
    r
}
/// As after an idle end: no daemon, and no stop mark.
fn idle() -> Repo {
    let r = Repo::new();
    r.run(&["start"], 0);
    let end = Instant::now() + Duration::from_secs(5);
    let (s, owner) = (r.layout().unwrap(), owner(&r).unwrap());
    socket::call(&s, &owner, &Request::Shutdown, end)
        .unwrap()
        .unwrap();
    ends(&fs::File::open(s.lifetime_lock().unwrap()).unwrap());
    r
}
pub(super) fn owner(r: &Repo) -> Option<socket::Pong> {
    socket::ping(&r.layout()?, Instant::now() + Duration::from_secs(5)).ok()
}
fn start(r: &Repo) -> Child {
    let mut start = r.cli();
    start.arg("start").stdout(Stdio::piped());
    start.stderr(Stdio::piped()).spawn().unwrap()
}
/// A daemon that waits for the store, its start and its lifetime lock.
fn waiting(r: &Repo) -> (Child, fs::File) {
    let start = start(r);
    let end = Instant::now() + Duration::from_secs(10);
    while owner(r).is_none_or(|o| o.lifecycle != Lifecycle::Starting) {
        assert!(Instant::now() < end, "no daemon starts");
        thread::sleep(Duration::from_millis(5));
    }
    let lock = r.layout().unwrap().lifetime_lock().unwrap();
    (start, fs::File::open(lock).unwrap())
}
fn ends(lock: &fs::File) {
    let end = Instant::now() + Duration::from_secs(10);
    while lock.try_lock().is_err() {
        assert!(Instant::now() < end, "the waiting daemon stays");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_start_waits_for_another_process_to_finish_its_write() {
    for store in ["store.sqlite", "code.sqlite", "lint.sqlite"] {
        let r = stopped();
        let writing = Writing::to(&r, store);
        // From here on, so that a loaded machine does not shorten the wait.
        let (start, _lock) = waiting(&r);
        thread::sleep(2 * HELD);
        drop(writing);
        let out = start.wait_with_output().unwrap();
        assert!(out.status.success(), "{out:?}");
        // 032-714: a slow start had left no trace.
        told(&r, &format!("slow start: opening {store} "));
        told(&r, "slow start: until it answered, in all ");
    }
}

/// Waits for `text` in the log of the clone's own worktree.
fn told(r: &Repo, text: &str) {
    let log = r.dir.join(format!("logs/daemon-{}.log", r.id));
    let end = Instant::now() + Duration::from_secs(10);
    while !fs::read_to_string(&log).is_ok_and(|t| t.contains(text)) {
        assert!(Instant::now() < end, "no line: {text}");
        thread::sleep(Duration::from_millis(20));
    }
}

#[test]
fn a_hook_starts_the_daemon_beside_another_process_that_writes() {
    for event in ["SessionStart", "PostToolUse"] {
        let r = idle();
        Writing::to(&r, "store.sqlite").a_moment(|| r.hook(event));
        let owner = owner(&r).expect("a daemon serves");
        assert_eq!(owner.lifecycle, Lifecycle::Ready, "{event}");
    }
}

#[test]
fn two_starts_beside_a_write_get_one_daemon() {
    // Two starts that both clear a stop mark can refuse each other.
    let r = idle();
    let mut words = vec![];
    Writing::to(&r, "store.sqlite").a_moment(|| {
        for start in [start(&r), start(&r)] {
            let out = start.wait_with_output().unwrap();
            assert!(out.status.success(), "{out:?}");
            let text = String::from_utf8(out.stdout).unwrap();
            words.push(text.split(' ').nth(2).unwrap().to_owned());
        }
    });
    // Whichever registers the worktree says so, whoever launched.
    words.sort();
    assert_eq!(words[1], "spawned", "{words:?}");
    assert!(["alive", "spawned"].contains(&&*words[0]), "{words:?}");
    let owner = owner(&r).expect("a daemon serves");
    assert_eq!(owner.lifecycle, Lifecycle::Ready);
}

#[test]
fn a_stop_ends_a_daemon_that_waits_for_a_store() {
    let r = stopped();
    let writing = Writing::to(&r, "store.sqlite");
    let (start, lock) = waiting(&r);
    let out = r.run(&["stop"], 0);
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("Squeal daemon stopped for "), "{text}");
    ends(&lock);
    assert!(!start.wait_with_output().unwrap().status.success());
    drop(writing);
    // Nothing came after it, and a later start serves.
    assert!(owner(&r).is_none());
    drop(lock);
    r.run(&["start"], 0);
}

#[test]
fn a_daemon_that_waits_for_a_store_leaves_a_deleted_clone() {
    let r = stopped();
    let writing = Writing::to(&r, "store.sqlite");
    let (start, lock) = waiting(&r);
    fs::remove_dir_all(&r.root).unwrap();
    ends(&lock);
    assert!(!start.wait_with_output().unwrap().status.success());
    assert!(!r.root.exists(), "it wrote into the deleted clone");
    drop(writing);
}
