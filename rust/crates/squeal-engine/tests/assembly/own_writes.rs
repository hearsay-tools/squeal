//! 032-1318. A test that fails writes a picture or a log into a folder that Git
//! ignores and that stood there before. The run can keep no result then, but its
//! failure is told, and what it writes does not end it.
use super::scratch::{gives_up, paused, spec, start};
use super::*;

#[path = "own_writes/mixed.rs"]
mod mixed;
#[path = "own_writes/module.rs"]
mod module;
#[path = "own_writes/pace.rs"]
mod pace;
#[path = "own_writes/saved.rs"]
mod saved;

const SHOT: &str = "const p='out/d/shot-'+process.hrtime.bigint();";
const BACK: &str = "if(!fs.existsSync(p))fs.writeFileSync(p,'1');fs.readFileSync(p);";
/// The runner sees no write of a child, as of a server that the setup started.
const CHILD: &str = "fs.mkdirSync('out/d',{recursive:true});\
execFileSync('/bin/sh',['-c','printf 1 >\"$0\"',p]);fs.readFileSync(p);";
const LIST: &str = "fs.readdirSync('out/d');execFileSync('/bin/sh',['-c','printf 1 >\"$0\"',p]);";

fn begin(name: &str, body: &str) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    let e = start(&t, "out/\n", &[], &["out/d/old", "out/config"], body);
    (t, e)
}

fn failed(file: &squeal_engine::outcomes::FileOutcome) -> bool {
    file.states.iter().any(|s| s.outcome == Outcome::Fail)
}

/// It says nothing, and it is not that it was ended.
fn refused(batch: &ResultBatch) {
    let file = &batch.files[0];
    let no = matches!(file.decision, Decision::Stale | Decision::Unstable);
    assert!(
        no && batch.end == End::Completed && !failed(file),
        "{file:?}"
    );
}

/// Its failure was seen, and no key has it.
fn told(e: &WorktreeEngine, batch: &ResultBatch) {
    let file = &batch.files[0];
    assert_eq!((batch.end, file.decision), (End::Completed, Decision::Seen));
    assert!(failed(file), "{:?}", file.states);
    let known = e.status().files[0].known.clone().unwrap();
    assert_eq!(known.key, None);
    assert!(known.states.iter().any(|s| s.outcome == Outcome::Fail));
    assert!(!e.status().files[0].current);
}

/// Its key moves with each run, so it runs three times and then rests. Each
/// run says the same.
fn rests(e: &mut WorktreeEngine) {
    for _ in 0..3 {
        let batch = result(e, 0);
        told(e, &batch);
        if e.status().files[0].phase == Some(Phase::Unknown) {
            return;
        }
    }
    panic!("it runs on: {:?}", e.status().files[0]);
}

/// Let a look find what the paused run has written.
fn look(e: &mut WorktreeEngine) {
    let before = e.status().revision;
    e.reconcile();
    let since = Instant::now();
    until(|| {
        assert!(pump(e, 0).is_none(), "the run was ended");
        e.status().revision > before || since.elapsed() > Duration::from_secs(2)
    });
    for _ in 0..50 {
        assert!(pump(e, 0).is_none(), "the run was ended");
        std::thread::sleep(Duration::from_millis(4));
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_failure_is_told_though_the_test_looks_at_what_it_wrote() {
    for write in [BACK, CHILD, LIST] {
        let body = format!("{SHOT}{write}await pause();throw Error('broken');");
        let (t, mut e) = begin("told", &body);
        rests(&mut e);
        // From now on the names are inputs, so its own writes move its key.
        fs::remove_file(t.0.join("entered")).unwrap();
        fs::write(t.0.join("gate"), "").unwrap();
        spec(&t, "a.test.mjs", &format!("{body}/*edited*/"));
        e.reconcile();
        paused(&t, &mut e);
        look(&mut e);
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = result(&mut e, 0);
        told(&e, &batch);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_pass_with_the_same_writes_is_still_refused() {
    for write in [BACK, CHILD, LIST] {
        let (_t, mut e) = begin("passes", &format!("{SHOT}{write}"));
        // Nobody saw who wrote the file of `CHILD`, so it is a new input each time.
        let reason = match write {
            CHILD => "3 runs in a row read paths no earlier run had read",
            _ => "inputs changed during 3 runs in a row",
        };
        gives_up(&mut e, reason);
        e.shutdown().unwrap();
    }
}

/// The failure of the code before the edit is no news of the code after it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_ends_such_a_run_and_its_failure_is_not_told() {
    for write in [BACK, LIST] {
        let body = format!("{SHOT}{write}await pause();throw Error('broken');");
        let (t, mut e) = begin("edited", &body);
        rests(&mut e);
        fs::remove_file(t.0.join("entered")).unwrap();
        fs::write(t.0.join("gate"), "").unwrap();
        spec(&t, "a.test.mjs", &format!("{body}/*edited*/"));
        e.reconcile();
        paused(&t, &mut e);
        look(&mut e);
        spec(&t, "a.test.mjs", "");
        e.reconcile();
        // The gate is never opened: only a cancel ends this run.
        let mut last = result(&mut e, 0);
        while last.files[0].decision != Decision::Accepted {
            assert!(!failed(&last.files[0]), "{last:?}");
            last = result(&mut e, 0);
        }
        assert!(!failed(&last.files[0]));
        assert!(e.status().files[0].current);
        e.shutdown().unwrap();
    }
}

/// Neither is told: the test read a file that somebody else changed meanwhile.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_file_that_another_process_changed_refuses_the_run() {
    let shot = format!("{SHOT}{BACK}");
    for (read, end) in [
        // Not below the folder that the run wrote.
        ("out/config", "throw Error('broken');"),
        ("out/config", ""),
        // Below it, but a PASS rests on what it read.
        ("out/d/old", ""),
    ] {
        let t = Scratch::new("changed");
        fs::write(t.0.join("gate"), "").unwrap();
        let body = format!("read('{read}','old');{shot}await pause();{end}");
        let mut e = start(&t, "out/\n", &[], &["out/d/old", "out/config"], &body);
        paused(&t, &mut e);
        t.write(read, "new");
        fs::remove_file(t.0.join("gate")).unwrap();
        let batch = result(&mut e, 0);
        refused(&batch);
        e.shutdown().unwrap();
    }
}

/// The same when the file is an input already. That does not end the run, as
/// nobody can tell who changed it, but its failure may be of the old file.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_ignored_input_that_another_process_changed_refuses_the_failure() {
    let body = format!("fs.readFileSync('out/config');{SHOT}{BACK}await pause();throw Error('x');");
    let (t, mut e) = begin("input", &body);
    // No key had that file before.
    refused(&result(&mut e, 0));
    rests(&mut e);
    fs::remove_file(t.0.join("entered")).unwrap();
    fs::write(t.0.join("gate"), "").unwrap();
    spec(&t, "a.test.mjs", &format!("{body}/*edited*/"));
    e.reconcile();
    paused(&t, &mut e);
    t.write("out/config", "new");
    look(&mut e);
    fs::remove_file(t.0.join("gate")).unwrap();
    refused(&result(&mut e, 0));
    // The next one is of the new file.
    let batch = result(&mut e, 0);
    told(&e, &batch);
    e.shutdown().unwrap();
}

/// A file that the run wrote where Git does not ignore it, and one that it only
/// read: both stay in doubt as before.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_git_does_not_ignore_still_refuses_a_failure() {
    let t = Scratch::new("kept");
    let body = "fs.readdirSync('data');fs.writeFileSync('data/t','1');throw Error('broken');";
    let mut e = start(&t, "out/\n", &["data/one"], &[], body);
    let batch = result(&mut e, 0);
    refused(&batch);
    e.shutdown().unwrap();
}
