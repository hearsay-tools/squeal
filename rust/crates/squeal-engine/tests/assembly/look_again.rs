//! 032-573. A file that is written while the engine reads it fails the look at
//! the disk. That says nothing about the runs and the runners.
use super::scratch::{paused, start};
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// Writes `made.txt` until dropped. It is so long that it grows during each read.
pub(super) struct Writer(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Writer {
    pub fn new(t: &Scratch) -> Self {
        use std::io::Write;
        let mut file = fs::File::create(t.0.join("repo/made.txt")).unwrap();
        file.write_all(&vec![b'x'; 8 << 20]).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let seen = stop.clone();
        let thread = std::thread::spawn(move || {
            while !seen.load(Relaxed) {
                file.write_all(b"x").unwrap();
                std::thread::sleep(Duration::from_micros(200));
            }
        });
        Self(stop, Some(thread))
    }
}
impl Drop for Writer {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
        self.1.take().unwrap().join().unwrap();
    }
}

/// A run that waits at the gate, and the clock of the engine.
fn running(name: &str) -> (Scratch, WorktreeEngine, Instant) {
    let t = Scratch::new(name);
    let mut e = start(&t, "", &[], &[], "await pause();");
    t.write("../gate", "");
    paused(&t, &mut e);
    (t, e, Instant::now())
}
fn ms(clock: Instant) -> u64 {
    clock.elapsed().as_millis() as u64
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_written_during_the_look_drops_no_run_and_no_runner() {
    for ends_meanwhile in [false, true] {
        let (t, mut e, clock) = running(&format!("look-{ends_meanwhile}"));
        let (run, hosts) = (e.active_tier().unwrap().id, e.status().hosts);
        let writer = Writer::new(&t);
        e.reconcile();
        let mut opened = false;
        until(|| {
            let ended = pump(&mut e, ms(clock));
            assert!(ended.is_none(), "{ended:?}");
            let s = e.status();
            assert_eq!((s.last_loss, s.problem), (None, None));
            if ends_meanwhile && !opened && ms(clock) > 200 {
                fs::remove_file(t.0.join("gate")).unwrap();
                opened = true;
            }
            ms(clock) > 1500
        });
        assert_eq!(e.active_tier().map(|t| t.id), Some(run));
        assert_eq!(e.status().hosts, hosts);
        // An edit of another file is seen as well.
        t.write("other.txt", "new");
        drop(writer);
        if !ends_meanwhile {
            fs::remove_file(t.0.join("gate")).unwrap();
        }
        let mut batch = None;
        until(|| {
            batch = pump(&mut e, ms(clock));
            batch.is_some()
        });
        let batch = batch.unwrap();
        assert_eq!(batch.end, End::Completed);
        assert_eq!(batch.files[0].decision, Decision::Accepted, "{batch:?}");
        for name in ["made.txt", "other.txt"] {
            let id = e.ledger().paths().lookup(name.as_bytes()).unwrap();
            assert!(e.ledger().record(id).is_some(), "{name}");
        }
        assert_eq!(e.status().hosts, hosts);
        e.shutdown().unwrap();
    }
}

/// Nothing is kept for ever on a disk that cannot be read, and what the engine
/// did before is still what gets it out.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_is_always_written_ends_the_wait() {
    let (t, mut e, clock) = running("look-ends");
    let writer = Writer::new(&t);
    e.reconcile();
    let mut ended = None;
    until(|| {
        ended = pump(&mut e, ms(clock));
        ended.is_some()
    });
    assert!(ms(clock) > 3000);
    assert_eq!(ended.unwrap().end, End::Lost);
    assert!(e.status().last_loss.is_some());
    drop(writer);
    fs::remove_file(t.0.join("gate")).unwrap();
    until(|| {
        let batch = pump(&mut e, ms(clock));
        batch.is_some_and(|b| b.files[0].decision == Decision::Accepted)
    });
    e.shutdown().unwrap();
}

/// A reader that compares is told no, and costs no run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_comparison_during_a_disturbed_look_drops_no_run() {
    let (t, mut e, clock) = running("look-compares");
    let run = e.active_tier().unwrap().id;
    until(|| {
        pump(&mut e, ms(clock));
        e.control().ready
    });
    let writer = Writer::new(&t);
    let end = Instant::now() + Duration::from_secs(10);
    let mut answer = None;
    until(|| {
        answer = e.poll_confirm_inputs(1_000, end).unwrap();
        answer.is_some()
    });
    assert_eq!(answer, Some(false));
    let asked = ms(clock);
    until(|| {
        assert!(pump(&mut e, ms(clock)).is_none());
        assert!(!e.control().ready);
        ms(clock) > asked + 300
    });
    assert_eq!(e.status().last_loss, None);
    assert_eq!(e.active_tier().map(|t| t.id), Some(run));
    drop(writer);
    fs::remove_file(t.0.join("gate")).unwrap();
    until(|| {
        let batch = pump(&mut e, ms(clock));
        batch.is_some_and(|b| b.files[0].decision == Decision::Accepted)
    });
    e.shutdown().unwrap();
}
