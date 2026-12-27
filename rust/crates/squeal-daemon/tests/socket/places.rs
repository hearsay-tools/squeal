//! 032-1015. A hook has one try and little time, so its call is not refused
//! because others are there: it has places of its own and waits for one.
use super::hooks::cancel;
use super::protocol::{raw, request};
use super::*;
use squeal_hooks::{Action, Reply as HookReply};
use squeal_json::array;
use std::io::Write;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};

/// A hook takes `hold`, and any other call as long as it may.
struct Slow {
    hold: Duration,
    hooks: AtomicUsize,
    commands: AtomicUsize,
    stop: AtomicBool,
    now: Mutex<(usize, usize)>,
}
impl Slow {
    fn new(hold: Duration) -> Arc<Self> {
        Arc::new(Self {
            hold,
            hooks: AtomicUsize::new(0),
            commands: AtomicUsize::new(0),
            stop: AtomicBool::new(false),
            now: Mutex::default(),
        })
    }
    fn most(&self) -> usize {
        self.now.lock().unwrap().1
    }
}
impl Handler for Slow {
    fn handle(&self, req: Request, end: Instant) -> Reply {
        let Request::Hook { hook, .. } = req else {
            self.commands.fetch_add(1, SeqCst);
            while Instant::now() < end && !self.stop.load(SeqCst) {
                thread::sleep(Duration::from_millis(2));
            }
            return Err(Refusal::Unavailable);
        };
        self.hooks.fetch_add(1, SeqCst);
        {
            let mut now = self.now.lock().unwrap();
            now.0 += 1;
            now.1 = now.1.max(now.0);
        }
        thread::sleep(self.hold);
        self.now.lock().unwrap().0 -= 1;
        let Action::Cancel(id) = hook.action else {
            return Err(Refusal::Invalid);
        };
        Ok(HookReply::Cancelled(id).encode()?)
    }
}

fn by(ms: u64) -> Instant {
    Instant::now() + Duration::from_millis(ms)
}

fn until(what: &str, done: impl Fn() -> bool) {
    let end = by(3000);
    while !done() {
        assert!(Instant::now() < end, "{what}");
        thread::sleep(Duration::from_millis(2));
    }
}

/// How many of `n` hooks at once got their answer.
fn answered(scratch: &Scratch, owner: &Pong, hook: &Request, n: usize) -> usize {
    thread::scope(|scope| {
        let ask = || call(scratch, owner, hook, by(4000));
        let calls: Vec<_> = (0..n).map(|_| scope.spawn(ask)).collect();
        let calls = calls.into_iter().map(|c| c.join().unwrap().unwrap());
        calls.filter(Result::is_ok).count()
    })
}

#[test]
fn ten_hooks_at_once_all_get_their_answer() {
    let (tmp, scratch, lock) = fixture();
    let hook = cancel(&tmp.path().canonicalize().unwrap());
    let slow = Slow::new(Duration::from_millis(300));
    let server = Server::bind(&scratch, &lock, slow.clone()).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    assert_eq!(answered(&scratch, &owner, &hook, 10), 10);
    // No one of them waited for another: an edit can hold its place for long.
    assert_eq!(slow.most(), 10);
    server.close().unwrap();
}

#[test]
fn commands_that_wait_take_no_place_of_a_hook() {
    let (tmp, scratch, lock) = fixture();
    let hook = cancel(&tmp.path().canonicalize().unwrap());
    let slow = Slow::new(Duration::ZERO);
    let server = Server::bind(&scratch, &lock, slow.clone()).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    let refresh = Request::Refresh {
        registration: "cd".repeat(16),
        root: "/root".into(),
        files: false,
    };
    thread::scope(|scope| {
        for _ in 0..8 {
            scope.spawn(|| call(&scratch, &owner, &refresh, by(5000)));
        }
        until("eight commands", || slow.commands.load(SeqCst) == 8);
        // Commands ask again by themselves.
        let ninth = call(&scratch, &owner, &refresh, soon()).unwrap();
        let answer = call(&scratch, &owner, &hook, soon());
        slow.stop.store(true, SeqCst);
        assert_eq!(ninth, Err(Refusal::Busy));
        assert!(answer.unwrap().is_ok());
    });
    server.close().unwrap();
}

#[test]
fn a_hook_without_a_place_waits_for_one() {
    let (tmp, scratch, lock) = fixture();
    let hook = cancel(&tmp.path().canonicalize().unwrap());
    let slow = Slow::new(Duration::from_millis(100));
    let server = Server::bind(&scratch, &lock, slow.clone()).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    assert_eq!(answered(&scratch, &owner, &hook, 80), 80);
    assert!(slow.most() < 80, "{} at once", slow.most());
    server.close().unwrap();
}

/// Its process has ended, so nobody would hear the answer.
#[test]
fn a_hook_that_gave_up_takes_no_place() {
    let (tmp, scratch, lock) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let hook = cancel(&root);
    let slow = Slow::new(Duration::from_millis(400));
    let server = Server::bind(&scratch, &lock, slow.clone()).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    thread::scope(|scope| {
        let first = scope.spawn(|| answered(&scratch, &owner, &hook, 32));
        until("every place is taken", || slow.hooks.load(SeqCst) == 32);
        let wait = format!("w{}", "12".repeat(16));
        let action = array![1, "pi", "s", "main", array!["cancel", wait]];
        let params = array![root.to_str().unwrap(), "ef".repeat(16), action];
        let packet = request(
            9,
            VERSION,
            scratch.clone_id(),
            server.incarnation(),
            4000,
            params,
        );
        for _ in 0..8 {
            raw(&scratch).write_all(&packet).unwrap();
        }
        let last = answered(&scratch, &owner, &hook, 1);
        assert_eq!((first.join().unwrap(), last), (32, 1));
    });
    assert_eq!(slow.hooks.load(SeqCst), 33);
    server.close().unwrap();
}

#[test]
fn independent_half_closed_queued_hook_keeps_its_reply_once() {
    let (tmp, scratch, lock) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let hook = cancel(&root);
    let slow = Slow::new(Duration::from_millis(400));
    let server = Server::bind(&scratch, &lock, slow.clone()).unwrap();
    server.ready();
    let owner = ping(&scratch, soon()).unwrap();
    thread::scope(|scope| {
        let first = scope.spawn(|| answered(&scratch, &owner, &hook, 32));
        until("all slots used", || slow.hooks.load(SeqCst) == 32);
        let action = array![1, "pi", "s", "main", array!["cancel", format!("w{}", "12".repeat(16))]];
        let params = array![root.to_str().unwrap(), "ef".repeat(16), action];
        let packet = request(9, VERSION, scratch.clone_id(), server.incarnation(), 1800, params);
        let mut queued = raw(&scratch);
        let began = Instant::now();
        queued.write_all(&packet).unwrap();
        queued.shutdown(std::net::Shutdown::Write).unwrap();
        let ordinary = scope.spawn(|| call(&scratch, &owner, &hook, by(1800)).unwrap());
        assert_eq!(super::protocol::read(&mut queued)[2].as_bool(), Some(true));
        super::protocol::closed(&mut queued);
        assert!(ordinary.join().unwrap().is_ok());
        assert!(began.elapsed() < Duration::from_millis(1800));
        assert_eq!(first.join().unwrap(), 32);
        eprintln!("REVIEW half-closed and normal queue answers in {:?}", began.elapsed());
    });
    assert_eq!(slow.hooks.load(SeqCst), 34);
    server.close().unwrap();
}
