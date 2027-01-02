//! 032-1395. Waits for named files share one comparison of the worktree.
use super::*;
use std::thread;

const NAME: &str = "x.test.mjs";

/// One wait asks, and `more` others while the daemon is at the end of its comparison.
/// Before that answers, `meanwhile` runs. What the others are told, and the comparisons.
fn asked_beside(more: usize, meanwhile: fn(&Repo)) -> (Vec<io::Result<bool>>, usize) {
    let repo = Repo::live(fixture::journal::PASS, true);
    let (mut pool, _) = single_slot(&repo);
    let (cuts, asking) = (Arc::new(AtomicUsize::new(0)), Arc::new(AtomicUsize::new(0)));
    let (first, seen) = mpsc::channel();
    let (hold, release) = gate();
    let (counted, armed) = (cuts.clone(), asking.clone());
    install(&mut pool, move |cut, _| {
        if matches!(cut, Cut::Fresh)
            && armed.load(Ordering::SeqCst) > 0
            && counted.fetch_add(1, Ordering::SeqCst) == 0
        {
            first.send(()).unwrap();
            hold();
        }
    });
    let h = pool.start(settings(&repo.root)).unwrap();
    wait(|| {
        let seen = h.last_look(vec![NAME.into()], end());
        seen.is_ok_and(|s| current(&s))
    });
    asking.store(1, Ordering::SeqCst);
    let ask = || {
        let h = h.clone();
        let asking = asking.clone();
        thread::spawn(move || {
            asking.fetch_add(1, Ordering::SeqCst);
            h.last_look(vec![NAME.into()], end()).map(|s| current(&s))
        })
    };
    let one = ask();
    seen.recv_timeout(Duration::from_secs(12)).unwrap();
    let others: Vec<_> = (0..more).map(|_| ask()).collect();
    wait(|| asking.load(Ordering::SeqCst) == more + 2);
    thread::sleep(Duration::from_millis(200));
    meanwhile(&repo);
    release.send(()).unwrap();
    assert!(one.join().unwrap().unwrap());
    let told = others.into_iter().map(|t| t.join().unwrap()).collect();
    h.retire(end()).unwrap();
    (told, cuts.load(Ordering::SeqCst))
}

fn current(s: &projection::Projected) -> bool {
    let files = s.detail.as_ref().and_then(|d| d.as_ref().ok());
    files.is_some_and(|d| !d.files.is_empty() && d.files.iter().all(|f| f.current))
}

#[test]
#[ignore = "requires paired Node executables"]
fn one_comparison_answers_all_that_asked_before_it() {
    let (told, comparisons) = asked_beside(6, |_| ());
    assert!(told.iter().all(|t| matches!(t, Ok(true))), "{told:?}");
    assert_eq!(comparisons, 2);
}

/// The first comparison has not seen this edit, so it says nothing to them.
#[test]
#[ignore = "requires paired Node executables"]
fn a_comparison_answers_nobody_who_asked_after_it_began() {
    let (told, _) = asked_beside(6, |repo| {
        let file = repo.root.join(NAME);
        let text = fs::read_to_string(&file).unwrap();
        fs::write(&file, text + "\n// edited\n").unwrap();
    });
    assert!(!told.iter().any(|t| matches!(t, Ok(true))), "{told:?}");
}

/// Another worktree lets the imports grow between the projection and the last check of it.
#[test]
#[ignore = "requires paired Node executables"]
fn a_comparison_that_a_peer_outdates_is_refused() {
    let last = |h: &Handle| h.last_look(vec![NAME.into()], end()).map(|s| current(&s));
    let mut beside = Beside::new(BY_TREE);
    wait(|| last(&beside.a).is_ok_and(|current| current));
    let said = beside.ask(last);
    beside.a.retire(end()).unwrap();
    let refused = matches!(&said, Err(e) if e.kind() == io::ErrorKind::WouldBlock);
    assert!(refused, "{said:?}");
}
