//! 032-545: what a caller knows about its write once its deadline has passed.
use super::*;
use std::sync::{
    atomic::AtomicBool,
    mpsc::{Receiver, Sender, channel},
};

fn soon() -> Instant {
    Instant::now() + Duration::from_millis(50)
}

/// A write that says when it has begun and commits or rolls back when told.
fn told(main: &Writer) -> (Ticket<()>, Receiver<()>, Sender<bool>) {
    let (entered, begun) = channel();
    let (answer, end) = channel::<bool>();
    let job = Job::conditional("root", Priority::Edit, move |_| {
        entered.send(()).unwrap();
        Ok(end.recv().unwrap().then_some(()))
    });
    (main.submit(job).unwrap(), begun, answer)
}

#[test]
fn only_a_write_that_has_not_begun_is_withdrawn() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().canonicalize().unwrap();
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o700)).unwrap();
    crate::common::git(&root, &["init", "-q"]);
    let writers = Writers::open(&Scratch::initialize(&root).unwrap()).unwrap();
    let main = writers.writer(StoreKind::Main);

    let (first, begun, answer) = told(&main);
    begun.recv().unwrap();
    let (second, late, _answer) = told(&main);
    assert!(second.settle(soon()).is_none());
    assert!(!main.stuck());
    ANSWER_BY.set(Duration::from_millis(1));
    assert!(main.stuck(), "held for longer than any answer");
    ANSWER_BY.set(ANSWER);
    let release = thread::spawn(move || {
        thread::sleep(Duration::from_millis(200));
        answer.send(true).unwrap();
    });
    assert!(matches!(
        first.settle(soon()),
        Some(Completion::Committed(()))
    ));
    release.join().unwrap();

    // The same when another thread ends the wait, long before the deadline.
    let over = AtomicBool::new(true);
    let far = Instant::now() + Duration::from_secs(60);
    let (first, begun, answer) = told(&main);
    begun.recv().unwrap();
    let (second, never, _answer) = told(&main);
    assert!(second.settle_unless(&over, far).is_none());
    answer.send(true).unwrap();
    assert!(matches!(
        first.settle_unless(&over, far),
        Some(Completion::Committed(()))
    ));

    let (third, begun, answer) = told(&main);
    begun.recv().unwrap();
    for withdrawn in [late, never] {
        assert!(
            withdrawn.try_recv().is_err(),
            "a withdrawn write never runs"
        );
    }
    ANSWER_BY.set(Duration::from_millis(100));
    assert!(matches!(
        third.settle(soon()),
        Some(Completion::Ambiguous(_))
    ));
    answer.send(false).unwrap();
    writers.close().unwrap();
}
