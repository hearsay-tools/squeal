//! 032-1324. What stays refused since it writes what it reads runs for ever, but
//! not every ten minutes.
use super::*;

const MINUTE: u64 = 60_000;
const FIXED: &str = "fs.existsSync('out/d/fixed');fs.writeFileSync('out/d/fixed',p);\
fs.readFileSync('out/d/fixed');";

/// The next run, and how many seconds it let wait for itself.
fn next(e: &mut WorktreeEngine, now: &mut u64) -> (ResultBatch, u64) {
    let (batch, waited) = go(e, now, || false);
    (batch.unwrap(), waited)
}

/// The same, or only until `stop`.
fn go(
    e: &mut WorktreeEngine,
    now: &mut u64,
    stop: impl Fn() -> bool,
) -> (Option<ResultBatch>, u64) {
    let (since, begun) = (*now, Instant::now());
    for n in 1.. {
        assert!(
            begun.elapsed() < Duration::from_secs(20),
            "{:?}",
            e.status()
        );
        let batch = pump(e, *now);
        if batch.is_some() || stop() {
            return (batch, (*now - since) / 1_000);
        }
        let files = e.status().files;
        let rests = files.iter().any(|f| f.phase == Some(Phase::Unknown));
        // Short steps first, so that a short rest is not read as a long one. A
        // regular look gets its time between two long ones.
        *now += match *now - since {
            waited if rests && waited < MINUTE => 1_000,
            _ if rests && n % 20 == 0 => 5 * MINUTE,
            _ => 1,
        };
        std::thread::sleep(Duration::from_millis(2));
    }
    unreachable!()
}

fn summary(batch: &ResultBatch) -> String {
    let states = batch.files[0].states.iter();
    let text = states.filter_map(|s| s.summary.as_ref()).next();
    text.map(|s| s.to_string_lossy().to_string())
        .unwrap_or_default()
}

/// Whether the message names hours.
fn hours(batch: &ResultBatch) -> bool {
    let file = &batch.files[0];
    let refused = matches!(file.decision, Decision::Stale | Decision::Unstable);
    assert!(refused && batch.end == End::Completed, "{file:?}");
    summary(batch).contains("next try in ")
}

/// Runs that are refused until the next one waits for hours. If the test writes in a
/// folder that it `lists`, one tells soon that nobody else does (032-1394).
fn slow(e: &mut WorktreeEngine, now: &mut u64, lists: bool) {
    for rested in [false, false, false, true] {
        let (batch, waited) = next(e, now);
        let wait = match rested {
            true if lists => 1..4,
            true => 30..40,
            false => 0..1,
        };
        assert!(wait.contains(&waited), "{waited}");
        assert_eq!(hours(&batch), rested);
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn own_writes_alone_go_on_to_the_hours() {
    for write in [BACK, CHILD, LIST] {
        let (_t, mut e) = begin("hours", &format!("{SHOT}{write}"));
        let mut now = 0;
        slow(&mut e, &mut now, write == LIST);
        for hour in [1, 2] {
            let (batch, waited) = next(&mut e, &mut now);
            assert!(hours(&batch) && waited / 3_600 == hour, "{waited}");
        }
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn another_move_has_the_short_row() {
    for (write, name) in [
        (BACK, "a.test.mjs"),
        (BACK, "out/config"),
        (LIST, "data.txt"),
        (LIST, "out/config"),
        // Its own file, which it also asks for before it writes it.
        (FIXED, "out/d/fixed"),
    ] {
        let body = |n| {
            let reads = "fs.readFileSync('out/config');fs.readFileSync('data.txt');";
            format!("{SHOT}{reads}{write}await pause();/*{n}*/")
        };
        let t = Scratch::new("short");
        let old = &["out/d/old", "out/config"];
        let mut e = start(&t, "out/\n", &["data.txt"], old, &body(1));
        let change = |n| match name {
            "a.test.mjs" => spec(&t, name, &body(n)),
            _ => t.write(name, &n.to_string()),
        };
        let mut now = 0;
        slow(&mut e, &mut now, write == LIST);
        // During the rest.
        change(2);
        e.reconcile();
        until(|| {
            assert!(pump(&mut e, now).is_none());
            e.status().files[0].phase != Some(Phase::Unknown)
        });
        slow(&mut e, &mut now, write == LIST);
        if write == FIXED {
            // Beside a run nobody can tell it from the test's own write.
            e.shutdown().unwrap();
            continue;
        }
        // Beside the next run, which writes too.
        fs::remove_file(t.0.join("entered")).unwrap();
        fs::write(t.0.join("gate"), "").unwrap();
        let entered = || t.0.join("entered").exists();
        let (batch, waited) = go(&mut e, &mut now, entered);
        assert!(batch.is_none() && waited / 3_600 == 1, "{waited}");
        change(3);
        e.reconcile();
        let since = Instant::now();
        let mut batch = None;
        while batch.is_none() && since.elapsed() < Duration::from_millis(500) {
            batch = pump(&mut e, now);
            std::thread::sleep(Duration::from_millis(4));
        }
        fs::remove_file(t.0.join("gate")).unwrap();
        // Nothing of the run that it cut, or a short rest.
        let batch = batch.unwrap_or_else(|| next(&mut e, &mut now).0);
        assert!(!summary(&batch).contains("next try in "), "{batch:?}");
        let (batch, waited) = next(&mut e, &mut now);
        assert!(waited <= 600, "{name} {waited} {batch:?}");
        e.shutdown().unwrap();
    }
}

/// A daemon that starts again knows nothing of the pause. It is owed a run, whether
/// somebody changed the file meanwhile or not.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_restart_ends_the_pause() {
    for changed in [false, true] {
        let body = format!("{SHOT}{FIXED}read('out/config','old');");
        let (t, mut e) = begin("restart", &body);
        slow(&mut e, &mut 0, false);
        let owed = e.handover().queued.into_iter().map(|(file, _)| file);
        let owed: Vec<_> = owed.collect();
        assert_eq!(owed.len(), 1);
        let seed = crate::owed::seed_of(&e, true);
        e.shutdown().unwrap();
        if changed {
            t.write("out/config", "new");
        }
        let mut e = crate::owed::restart(&t, seed, owed);
        // The short row, and a failure says what the run has read.
        let mut now = 0;
        let mut told = false;
        for _ in 0..3 {
            let (batch, _) = next(&mut e, &mut now);
            told |= failed(&batch.files[0]);
        }
        assert!(now < 30_000, "{now}");
        assert_eq!(told, changed);
        e.shutdown().unwrap();
    }
}

/// Somebody waits to hear that it is repaired.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_test_that_failed_last_never_waits_for_hours() {
    let broken = "if(fs.existsSync('../broken'))throw Error('broken');";
    let t = Scratch::new("failed");
    fs::write(t.0.join("broken"), "").unwrap();
    let body = format!("{SHOT}{BACK}{broken}");
    let mut e = start(&t, "out/\n", &[], &["out/d/old"], &body);
    let mut now = 0;
    let (batch, _) = next(&mut e, &mut now);
    assert!(failed(&batch.files[0]), "{batch:?}");
    fs::remove_file(t.0.join("broken")).unwrap();
    for n in 0..7 {
        let (batch, waited) = next(&mut e, &mut now);
        assert!(!failed(&batch.files[0]), "{batch:?}");
        assert!(!hours(&batch) && waited <= 660, "{n} {waited}");
    }
    e.shutdown().unwrap();
}
