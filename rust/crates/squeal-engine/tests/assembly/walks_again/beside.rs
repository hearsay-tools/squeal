//! 032-1377: an edit while a run of an earlier one goes on. Its own test comes
//! before the long list all the same, and the earlier run loses nothing.
use super::*;

const READERS: [usize; 6] = [7, 8, 9, 10, 11, 12];
/// It goes on until `release` if it begins when `open` is there.
const READER: &str = "import test from 'node:test';import './shared.mjs';import fs from 'node:fs';
test('x',async()=>{const p=process.env.TMPDIR;if(!fs.existsSync(p+'/open'))return;
for(let i=0;i<1500&&!fs.existsSync(p+'/done');++i)await new Promise(r=>setTimeout(r,10))});";

/// Six tests read an edited source. Some have run, everything is listed, and
/// the run of some others goes on.
fn open(name: &str) -> (Scratch, WorktreeEngine, Log) {
    let before = |t: &Scratch| {
        t.write("shared.mjs", "export default 1;");
        for n in READERS {
            t.write(&test(n), READER);
        }
    };
    let (t, mut e, mut log) = listed_as(name, (3, 3), before);
    edit(&t, &mut e, "shared.mjs");
    // The others begin only when all is listed.
    log.until(&mut e, |log, _| !log.runs.is_empty());
    assert!(log.lists.iter().all(|l| l.0), "{:?}", log.lists);
    fs::write(t.0.join("tmp/open"), "").unwrap();
    log.until(&mut e, |_, e| {
        let files = e.status().files;
        let mut runs = files.iter().map(|f| f.phase);
        e.control().ready && runs.any(|p| matches!(p, Some(Phase::Running(_))))
    });
    log.lists.clear();
    (t, e, log)
}

/// Changes something, and says which tests that reaches.
type Edit = (&'static str, fn(&Scratch, &Log) -> Vec<String>);
const EDITS: [Edit; 3] = [
    ("other", |t, _| {
        t.write("t05.mjs", "export default 3;");
        vec![test(5)]
    }),
    ("same", |t, _| {
        t.write("shared.mjs", "export default 3;");
        READERS.map(test).into()
    }),
    ("ended", |t, log| {
        let ran = log.runs[0][0].clone();
        t.write(&ran, &format!("{READER}//"));
        vec![ran]
    }),
];

/// `begun`: the listing for the edit has begun when the run ends. Else both are
/// seen at once.
fn beside((name, change): Edit, begun: bool) {
    let (t, mut e, mut log) = open(&format!("beside-{name}-{begun}"));
    let before = log.runs.concat();
    let files = e.status().files.into_iter();
    let going = files.filter(|f| matches!(f.phase, Some(Phase::Running(_))));
    let going: Vec<_> = going.map(|f| f.file.path).collect();
    let reached = change(&t, &log);
    e.reconcile();
    if begun {
        let revision = e.ledger().number();
        log.until(&mut e, |_, e| e.ledger().number() > revision);
        (0..3).for_each(|_| log.step(&mut e));
    }
    release(&t);
    // Nobody asks the engine until the run has ended, as beside a long listing.
    std::thread::sleep(Duration::from_millis(700));
    let since = before.len();
    log.until(&mut e, |log, _| {
        let ran = log.runs.concat().split_off(since);
        let times = |all: &[String], file: &String| all.iter().filter(|f| *f == file).count();
        let anew = |f: &String| times(&ran, f) > times(&going, f);
        reached.iter().any(anew)
    });
    // Its first listing is a part, of nothing but the edit's own tests.
    let first = log.lists.first().is_some_and(|(part, files)| {
        *part && !files.is_empty() && files.iter().all(|f| reached.contains(f))
    });
    assert!(first, "{name} {begun}: {:?} {:?}", log.lists, log.runs);
    log.rest(&mut e);
    for f in e.status().files {
        assert!(f.current, "{name} {begun}: {f:?}");
    }
    // The open run, what the edit reached and what had not run yet, each once.
    let mut ran = log.runs.concat().split_off(since);
    ran.sort();
    let left = READERS.map(test).into_iter();
    let left = left.filter(|f| !before.contains(f) && !reached.contains(f) && !going.contains(f));
    let mut due: Vec<_> = [&going, &reached].into_iter().flatten().cloned().collect();
    due.extend(left);
    due.sort();
    assert_eq!(ran, due, "{name} {begun}: {:?}", log.runs);
    assert_as_fresh(&t, e);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_beside_an_open_run_has_its_own_test_first() {
    for edit in EDITS {
        beside(edit, true);
        beside(edit, false);
    }
}

/// The whole list is published before the open run ends. The edit's tests are
/// queued by then, and another first part would only hold up that run.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_outlives_the_list_is_judged_without_a_first_part() {
    let (t, mut e, mut log) = open("outlives");
    edit(&t, &mut e, "t05.mjs");
    log.until(&mut e, |log, e| !log.lists.is_empty() && e.control().ready);
    release(&t);
    log.rest(&mut e);
    assert!(log.first_parts().is_empty(), "{:?}", log.lists);
    let count = |n: usize| log.runs.iter().flatten().filter(|f| **f == test(n)).count();
    assert_eq!(READERS.map(count), [1; 6], "{:?}", log.runs);
    assert_eq!(count(5), 1, "{:?}", log.runs);
    assert_as_fresh(&t, e);
}
