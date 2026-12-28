//! 032-573. A file that is written while the engine reads it fails the look at
//! the disk. That says nothing about the runs and the runners.
use super::scratch::{paused, start};
use super::*;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering::Relaxed},
};

/// Writes a file until dropped. It is so long that it grows during each read.
struct Writer(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Writer {
    fn new(t: &Scratch) -> Self {
        Self::of(&t.0.join("repo/made.txt"))
    }
    fn of(path: &std::path::Path) -> Self {
        use std::io::Write;
        let mut file = fs::File::create(path).unwrap();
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

/// An input of the run is written from one moment on: at the first call of git
/// after the new keys were saved, at the second, and so on. The last of them is
/// between the full look and the one that judges the run (032-579).
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn no_look_before_a_result_drops_the_run() {
    use std::os::unix::fs::PermissionsExt;
    let mut disturbed = 0;
    for at in 1.. {
        let t = Scratch::new(&format!("look-last-{at}"));
        let body = "fs.readFileSync('n.txt');await pause();";
        scratch::project(&t, "", &["n.txt"], &[], body);
        // With declared inputs git is asked once more after the full look.
        t.write(
            "squeal.config.json",
            r#"{"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},"inputs":["n.*"]}"#,
        );
        let git = t.0.join("git");
        let script = r#"#!/bin/sh
/usr/bin/git "$@"
code=$?
[ -e DIR/at ] || exit $code
read -r n < DIR/at
echo $((n-1)) > DIR/at
[ "$n" = 1 ] || exit $code
: > DIR/write
until [ -e DIR/written ]; do /bin/sleep 0.01; done
exit $code
"#;
        fs::write(&git, script.replace("DIR", t.0.to_str().unwrap())).unwrap();
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
        let mut e = WorktreeEngine::start(t.reg_with(git), Seed::default(), 0).unwrap();
        let clock = Instant::now();
        t.write("../gate", "");
        paused(&t, &mut e);
        let hosts = e.status().hosts;
        fs::remove_file(t.0.join("gate")).unwrap();
        until(|| {
            e.step(ms(clock), 1000).unwrap();
            let Some((token, write)) = e.pending() else {
                return false;
            };
            let saved = matches!(write, Write::Inventory(_));
            if saved {
                fs::write(t.0.join("at"), at.to_string()).unwrap();
            }
            e.ack(token).unwrap();
            saved
        });
        let ended = Arc::new(AtomicBool::new(false));
        let (dir, stop) = (t.0.clone(), ended.clone());
        let writer = std::thread::spawn(move || {
            while !dir.join("write").exists() {
                if stop.load(Relaxed) {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(1));
            }
            let writer = Writer::of(&dir.join("repo/n.txt"));
            fs::write(dir.join("written"), "").unwrap();
            std::thread::sleep(Duration::from_millis(400));
            drop(writer);
            true
        });
        let mut batch = None;
        until(|| {
            batch = pump(&mut e, ms(clock));
            let s = e.status();
            assert_eq!((s.last_loss, s.problem), (None, None), "at call {at}");
            batch.is_some()
        });
        ended.store(true, Relaxed);
        let wrote = writer.join().unwrap();
        let batch = batch.unwrap();
        assert_eq!(batch.end, End::Completed, "at call {at}");
        // The file is another one now, so its key must be too.
        assert_eq!(batch.files[0].decision == Decision::Accepted, !wrote);
        assert_eq!(e.status().hosts, hosts);
        e.shutdown().unwrap();
        if !wrote {
            break;
        }
        disturbed += 1;
    }
    assert!(disturbed > 1, "{disturbed}");
}

/// The short question gets the same timeout and no evidence, but does not
/// start Git. The deferred full look still has to find the edit (032-1100).
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_confirmation_that_cannot_finish_leaves_the_edit_for_the_engine() {
    use std::{io::ErrorKind, os::unix::fs::PermissionsExt};
    let t = Scratch::new("short-look");
    let git = t.0.join("git");
    t.write(
        "../git",
        r#"#!/bin/sh
if [ "$1" = status ] && [ -f ../slow ]; then
    echo called >> ../called
    /bin/sleep 0.4
fi
exec /usr/bin/git "$@"
"#,
    );
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    let mut e = WorktreeEngine::start(t.reg_with(git), Seed::default(), 0).unwrap();
    let first = result(&mut e, 0);
    assert_eq!(first.files[0].decision, Decision::Accepted);
    t.write("../slow", "");
    for _ in 0..3 {
        assert!(e.confirm_inputs(1_000).unwrap());
    }
    let expired = e.poll_confirm_named(1_000, Instant::now()).unwrap_err();
    let before = e.status();
    assert!(before.ready && before.files[0].current);
    t.write("n.mjs", "export default 2;");
    t.write("../called", "");
    let end = Instant::now() + Duration::from_millis(150);
    let err = e.poll_confirm_named(1_001, end).unwrap_err();
    assert_eq!(err.kind(), ErrorKind::TimedOut);
    let after = e.status();
    assert!(!after.ready && e.pending().is_none());
    assert_eq!(after.revision, before.revision);
    assert_eq!(after.files[0].key, before.files[0].key);
    assert_eq!((after.problem, after.last_loss), (None, None));
    let called = fs::read_to_string(t.0.join("called")).unwrap();
    fs::remove_file(t.0.join("slow")).unwrap();
    let next = result(&mut e, 0);
    assert_ne!(next.files[0].key, first.files[0].key);
    assert_eq!(next.files[0].decision, Decision::Accepted);
    assert!(
        next.files[0]
            .states
            .iter()
            .any(|s| s.outcome == Outcome::Fail)
    );
    assert!(e.confirm_inputs(1_002).unwrap());
    e.shutdown().unwrap();
    assert_eq!(called, "", "short confirmation started Git: {err}");
    assert_eq!(err.to_string(), expired.to_string());
}
