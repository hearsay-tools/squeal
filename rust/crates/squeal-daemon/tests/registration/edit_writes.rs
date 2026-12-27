//! 032-981: an edit takes three writes before its run and one after it. What
//! must hold between them, however soon the owner wakes.
use super::*;
use fixture::journal::PASS;
use squeal_engine::{assembly::Write, outcomes::Outcome};
use std::sync::atomic::AtomicBool;

/// The writer is held at one of the writes, and the owner is woken again and
/// again. A result can only be right if its key was saved first.
#[test]
#[ignore = "requires paired Node executables"]
fn no_run_starts_before_its_keys_are_saved() {
    for inventory in [false, true] {
        let repo = Repo::live(BLOCK, false);
        let (mut pool, _) = single_slot(&repo);
        let (block, release) = gate();
        let block = Mutex::new(Some(block));
        let (signal, held) = mpsc::channel();
        let armed = Arc::new(AtomicBool::new(false));
        let edited = armed.clone();
        let writer = repo.writer.clone();
        install(&mut pool, move |cut, j| {
            let next = match j.engine().pending() {
                Some((_, Write::Inventory(_))) => inventory,
                Some((_, Write::Revision(_))) => !inventory,
                _ => false,
            };
            if next && matches!(cut, Cut::BeforePoll) && edited.swap(false, Ordering::SeqCst) {
                let block = block.lock().unwrap().take().unwrap();
                let job = Job::new("gate", Priority::Edit, move |_| {
                    block();
                    Ok(())
                });
                drop(writer.submit(job).unwrap());
                wait(|| writer.stats().active);
                signal.send(()).unwrap();
            }
        });
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| h.last().is_ok_and(|o| o.ready));
        armed.store(true, Ordering::SeqCst);
        fs::write(repo.root.join("x.test.mjs"), format!("{BLOCK}\n// edited")).unwrap();
        held.recv_timeout(Duration::from_secs(10)).unwrap();
        for _ in 0..60 {
            h.answered();
            thread::sleep(Duration::from_millis(5));
            assert!(!h.last().unwrap().running, "inventory: {inventory}");
        }
        assert!(!h.temp().join("starts").exists());
        release.send(()).unwrap();
        wait(|| h.temp().join("starts").exists());
        let id = layout::worktree_id_for(&repo.root).unwrap();
        assert!(row(&repo, &id).0.is_some(), "the run has a saved key");
        fs::write(h.temp().join("go"), "").unwrap();
        wait(|| runs(&repo) > 0);
        assert!(!h.retire(end()).unwrap().failed);
    }
}

/// The owner dies right after one of the writes. The next one finds the edit,
/// runs it and never shows the pass from before it as current.
#[test]
#[ignore = "requires paired Node executables"]
fn an_owner_that_dies_between_the_writes_of_an_edit_loses_nothing() {
    const FAIL: &str = "import test from 'node:test'; test('works',()=>{throw Error('red')});";
    for write in 1..=4 {
        let repo = Repo::live(PASS, false);
        let (mut pool, _) = single_slot(&repo);
        let left = Arc::new(AtomicUsize::new(0));
        let writes = left.clone();
        let open = AtomicBool::new(false);
        install(&mut pool, move |cut, j| match cut {
            Cut::BeforePoll => open.store(j.engine().pending().is_some(), Ordering::SeqCst),
            Cut::Published if open.load(Ordering::SeqCst) && j.engine().pending().is_none() => {
                let one = |n: usize| n.checked_sub(1);
                let before = writes.fetch_update(Ordering::SeqCst, Ordering::SeqCst, one);
                assert_ne!(before, Ok(1), "dies after a write");
            }
            _ => (),
        });
        let h = pool.start(settings(&repo.root)).unwrap();
        wait(|| h.last().is_ok_and(|o| o.ready));
        let file = squeal_store::repos::TestFileRef::new("app", "x.test.mjs");
        h.request(vec![file], 2000, end()).unwrap();
        let state = |h: &Handle| {
            let file = h
                .status(true, end())
                .ok()?
                .detail?
                .files
                .into_iter()
                .next()?;
            let known = file.known.filter(|_| file.current)?;
            Some(known.states.iter().any(|s| s.outcome == Outcome::Fail))
        };
        wait(|| state(&h) == Some(false));
        left.store(write, Ordering::SeqCst);
        fs::write(repo.root.join("x.test.mjs"), FAIL).unwrap();
        wait(|| h.finished());
        assert!(h.retire(end()).unwrap().failed);
        assert_eq!(left.load(Ordering::SeqCst), 0);
        let next = pool.start(settings(&repo.root)).unwrap();
        wait(|| {
            let red = state(&next);
            assert_ne!(red, Some(false), "a pass of before the edit, write {write}");
            red == Some(true)
        });
        assert!(!next.retire(end()).unwrap().failed);
    }
}
