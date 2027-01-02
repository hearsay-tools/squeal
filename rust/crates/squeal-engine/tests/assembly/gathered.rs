//! 032-1034. In the first pass of a project, runs that end close together wait
//! for each other, and one look at the files judges them all.
use super::contract::children;
use super::discovery::busy::now;
use super::lanes::{FAIL, PASS, Watched};
use super::native::registration;
use super::python::python;
use super::*;
use squeal_engine::assembly::Haste;
use squeal_store::repos::TestFileRef;

pub(super) const LONG: Duration = Duration::from_secs(60);
pub(super) const NONE: Duration = Duration::ZERO;
pub(super) const ROOM: usize = 1 << 30;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Kit {
    Node,
    /// Its run reads a file that no walk names, so its key grows.
    Grows,
    Pytest,
}
use Kit::*;

/// `count` tests that each say that they run, and go on once `hold-<n>` is
/// gone. Each passes while the module beside it says 1.
pub(super) fn project(
    name: &str,
    kit: Kit,
    slots: usize,
    count: usize,
) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    if kit == Pytest {
        python(&t);
    }
    let _ = fs::remove_file(t.0.join("repo/a.test.mjs"));
    let runner = match kit {
        Pytest => r#""pytest":[{"name":"p","include":["test_*.py"],"batchSize":1}]"#,
        _ => r#""nodeTest":[{"name":"p","include":["*.test.mjs"]}]"#,
    };
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{{runner},"runner":{{"tierSize":{slots}}},"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}}}"#
        ),
    );
    let at = |f: String| squeal_json::Value::from(t.0.join(f).to_str().unwrap()).to_string();
    for n in 0..count {
        let (ran, held) = (at("ran".into()), at(format!("hold-{n}")));
        let fails = at(format!("fails-{n}"));
        let more = match kit {
            Grows => format!("await import(['.','late-{n}.mjs'].join('/'));"),
            _ => String::new(),
        };
        t.write(&format!("late-{n}.mjs"), "export default 1;");
        let module = module(kit, n);
        match kit {
            Pytest => t.write(
                &path(kit, n),
                &format!(
                    "import mod_{n}, os, time
def test_it():
    open({ran}, 'a').write('{n}\\n')
    while os.path.exists({held}): time.sleep(.005)
    assert mod_{n}.N == 1
"
                ),
            ),
            _ => t.write(
                &path(kit, n),
                &format!(
                    "import test from 'node:test';import {{N}} from './{module}';import fs from 'node:fs';
test('works',async()=>{{fs.appendFileSync({ran},'{n}\\n');{more}
while(fs.existsSync({held}))await new Promise(r=>setTimeout(r,5));
if(N!==1||fs.existsSync({fails}))throw Error('wrong');}});"
                ),
            ),
        }
        says(&t, kit, n, 1);
    }
    let reg = if kit == Pytest {
        registration(&t)
    } else {
        t.reg()
    };
    let e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    (t, e)
}
fn module(kit: Kit, n: usize) -> String {
    match kit {
        Pytest => format!("mod_{n}.py"),
        _ => format!("mod-{n}.mjs"),
    }
}
pub(super) fn path(kit: Kit, n: usize) -> String {
    match kit {
        Pytest => format!("test_{n}.py"),
        _ => format!("t{n}.test.mjs"),
    }
}
pub(super) fn says(t: &Scratch, kit: Kit, n: usize, value: u8) {
    let text = match kit {
        Pytest => format!("N = {value}\n"),
        _ => format!("export const N={value};"),
    };
    t.write(&module(kit, n), &text);
}
pub(super) fn hold(t: &Scratch, n: usize) {
    fs::write(t.0.join(format!("hold-{n}")), "").unwrap();
}
pub(super) fn release(t: &Scratch, n: usize) {
    fs::remove_file(t.0.join(format!("hold-{n}"))).unwrap();
}
pub(super) fn ran(t: &Scratch) -> Vec<usize> {
    let text = fs::read_to_string(t.0.join("ran")).unwrap_or_default();
    text.lines().map(|n| n.parse().unwrap()).collect()
}
pub(super) fn keep_on(w: &mut Watched, ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    w.until("time", |_| Instant::now() > end);
}

/// Four run and four wait. Three of the four have ended, others have their
/// places, and none of the three is judged. The fourth is the last number.
fn three_wait(name: &str, kit: Kit, count: usize) -> (Scratch, Watched, [usize; 4]) {
    let (t, mut e) = project(name, kit, 4, count);
    e.gather_for(LONG, ROOM);
    (0..count).for_each(|n| hold(&t, n));
    let mut w = Watched::new(e);
    w.until("four run", |_| ran(&t).len() == 4);
    let four: [usize; 4] = ran(&t).try_into().unwrap();
    four[..3].iter().for_each(|&n| release(&t, n));
    let places = 7.min(count);
    w.until("others run", |_| ran(&t).len() == places);
    if count > 7 {
        keep_on(&mut w, 200);
        assert!(w.batches.is_empty(), "{kit:?}: {:?}", w.batches);
    }
    (t, w, four)
}
pub(super) fn end(t: Scratch, mut w: Watched, kit: Kit) {
    w.e.gather_for(NONE, ROOM);
    let held = |entry: &fs::DirEntry| entry.file_name().to_string_lossy().starts_with("hold-");
    let files = fs::read_dir(&t.0).unwrap().map(|e| e.unwrap());
    files
        .filter(held)
        .for_each(|e| fs::remove_file(e.path()).unwrap());
    w.settled();
    for file in w.e.status().files {
        let says = file
            .known
            .unwrap()
            .states
            .iter()
            .all(|s| s.outcome == Outcome::Pass);
        assert!(says, "{kit:?} {:?}", file.file);
    }
    w.e.shutdown().unwrap();
}

/// The work for three runs is the work for one: a look at all files, and new
/// keys if they read something new. What pytest answers after that is keyed
/// once more.
fn one_look(kit: Kit) {
    let (t, mut w, four) = three_wait(&format!("gather-one-{kit:?}"), kit, 9);
    let (looks, keyed) = (w.e.judging_looks(), w.e.key_steps());
    w.e.gather_for(NONE, ROOM);
    w.until("three results", |w| w.batches.len() == 3);
    let keyed = w.e.key_steps() - keyed;
    assert_eq!(w.e.judging_looks() - looks, 1, "{kit:?}");
    let most = match kit {
        Node => 0,
        Grows => 1,
        Pytest => 2,
    };
    assert!(keyed <= most, "{kit:?}: {keyed}");
    for n in &four[..3] {
        assert_eq!(w.said(&path(kit, *n)), [PASS], "{kit:?}");
    }
    end(t, w, kit);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn one_look_judges_all_runs_that_ended_before_it() {
    one_look(Node);
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn one_listing_serves_all_runs_that_read_something_new() {
    one_look(Grows);
}
#[test]
fn one_answer_of_the_producer_serves_all_runs_that_ended_before_it() {
    one_look(Pytest);
}

/// The slots are filled again meanwhile, so the pass goes on.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_whole_pass_takes_fewer_looks_than_runs() {
    let (t, mut e) = project("gather-pass", Node, 4, 24);
    e.gather_for(Duration::from_millis(300), ROOM);
    let mut w = Watched::new(e);
    w.settled();
    let (looks, runs) = (w.e.judging_looks(), w.batches.len() as u64);
    assert!(looks * 2 <= runs + 4, "{looks} looks for {runs} runs");
    end(t, w, Node);
}

/// What ends the wait of the three at once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn nothing_that_somebody_waits_for_waits_for_other_runs() {
    type Reason = fn(&Scratch, &mut WorktreeEngine, [usize; 4]);
    let reasons: [(&str, Reason); 6] = [
        ("a hook asks", |_, e, _| e.set_asked(true)),
        ("a wait asks for its file", |_, e, four| {
            let key = String::new();
            e.await_files(&[(TestFileRef::new("p", path(Node, four[0])), key)])
        }),
        ("an edit", |t, _, _| {
            let waits = (0..9).find(|n| !ran(t).contains(n)).unwrap();
            says(t, Node, waits, 2);
        }),
        ("a named wait", |_, e, four| {
            let one = TestFileRef::new("p", path(Node, four[0]));
            e.request(&[one], now() + 60_000).unwrap()
        }),
        ("a failure", |t, _, four| {
            fs::write(t.0.join(format!("fails-{}", four[3])), "").unwrap();
            release(t, four[3]);
        }),
        ("large reports", |_, e, _| e.gather_for(LONG, 1)),
    ];
    for (why, reason) in reasons {
        let (t, mut w, four) = three_wait("gather-reason", Node, 9);
        reason(&t, &mut w.e, four);
        let own = |w: &Watched, n: usize| w.said(&path(Node, n));
        w.until(why, |w| four[..3].iter().all(|&n| !own(w, n).is_empty()));
        for &n in &four[..3] {
            assert_eq!(own(&w, n), [PASS], "{why}");
        }
        if why == "a failure" {
            w.until(why, |w| own(w, four[3]) == [FAIL]);
        }
        w.e.shutdown().unwrap();
    }
}

/// A wait for many, as for a folder, has no answer before the last of them. It
/// ends the wait of the runs once, and not with each of its files.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_wait_for_many_files_ends_the_wait_of_runs_with_its_last_one() {
    for asks in [false, true] {
        let (t, mut w, four) = three_wait("gather-many", Node, 12);
        let queued = (0..12).find(|n| !ran(&t).contains(n)).unwrap();
        let named = [four[0], four[3], queued].map(|n| TestFileRef::new("p", path(Node, n)));
        let question = named.clone().map(|file| (file, String::new()));
        let first = if asks { 2 } else { 0 };
        w.e.request(&named[first..], now() + 60_000).unwrap();
        let ask = |w: &mut Watched, ms| {
            for _ in 0..ms / 100 {
                if asks {
                    w.e.await_files(&question);
                }
                keep_on(w, 100);
            }
        };
        ask(&mut w, 300);
        release(&t, four[3]);
        w.until("the last one runs", |_| ran(&t).contains(&queued));
        ask(&mut w, 300);
        assert!(w.batches.is_empty(), "{asks}: {:?}", w.batches);
        assert!(!w.e.control().judging);
        release(&t, queued);
        let all = [four[0], four[1], four[2], four[3], queued];
        w.until("all five", |w| {
            all.iter().all(|&n| w.said(&path(Node, n)) == [PASS])
        });
        end(t, w, Node);
    }
}

/// A run that only waits for others is to everybody a run that goes on. What
/// is published stands beside it, up to the look that judges it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn what_is_published_stands_beside_runs_that_wait() {
    let (t, mut w, four) = three_wait("gather-stands", Node, 9);
    let c = w.e.control();
    assert!(c.ready && c.settling && !c.judging, "{c:?}");
    let file = TestFileRef::new("p", path(Node, four[0]));
    let status = w.e.status();
    let row = status.files.iter().find(|f| f.file == file).unwrap();
    let other = status.files.iter().find(|f| f.current);
    assert!(!row.current && other.is_none(), "{status:?}");
    let asked = [(file, row.key.clone())];
    assert_eq!(w.e.holding(c.revision, &asked), Some(true));
    // One of them is being saved. The others are not known, but soon.
    let clock = now();
    w.e.gather_for(NONE, ROOM);
    until(|| {
        w.e.step(clock, 1_000 + clock as i64).unwrap();
        w.e.pending().is_some()
    });
    assert!(w.e.control().judging);
    end(t, w, Node);
}

/// A save takes longer than a test. While somebody asks, no more runs wait for
/// theirs than there are slots, so there is soon a moment without any.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn while_somebody_asks_the_runs_that_ended_go_before_new_ones() {
    let (t, mut e) = project("gather-first", Node, 2, 40);
    e.gather_for(LONG, ROOM);
    let mut w = Watched::new(e);
    w.until("ten ended", |w| w.e.active_tiers().count() >= 12);
    let before = ran(&t).len();
    w.e.set_asked(true);
    until(|| {
        let clock = now();
        w.e.step(clock, 1_000 + clock as i64).unwrap();
        if let Some((token, _)) = w.e.pending() {
            keep_running(&mut w.e, 60);
            w.e.ack(token).unwrap();
        }
        !w.e.control().settling
    });
    let more = ran(&t).len() - before;
    assert!(more <= 6, "{more} started");
    end(t, w, Node);
}
/// The runs go on during a slow save.
fn keep_running(e: &mut WorktreeEngine, ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        let clock = now();
        e.step(clock, 1_000 + clock as i64).unwrap();
        std::thread::sleep(Duration::from_millis(2));
    }
}

/// The daemon is told of each result whether what follows from it can wait.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_result_of_an_edit_waits_for_none_and_a_failure_a_little() {
    let (t, mut e) = project("gather-hurries", Node, 2, 7);
    (0..7).for_each(|n| hold(&t, n));
    let end = Instant::now() + Duration::from_secs(20);
    let (mut told, mut own) = (vec![], None);
    while told.len() < 7 || e.control().running {
        assert!(Instant::now() < end, "{told:?}");
        e.step(now(), 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(batch) = write {
                told.push((batch.files[0].file.path.clone(), e.pending_haste()));
            }
            e.ack(token).unwrap();
        }
        if own.is_none() && ran(&t).len() == 2 {
            let fails = ran(&t)[0];
            let edited = (0..7).find(|n| !ran(&t).contains(n)).unwrap();
            fs::write(t.0.join(format!("fails-{fails}")), "").unwrap();
            says(&t, Node, edited, 2);
            (0..7).for_each(|n| release(&t, n));
            own = Some([fails, edited].map(|n| path(Node, n)));
        }
        std::thread::sleep(Duration::from_millis(3));
    }
    let own = own.unwrap();
    for (file, haste) in &told {
        let expected = match own.iter().position(|o| o == file) {
            Some(0) => Haste::Soon,
            Some(_) => Haste::Now,
            None => Haste::None,
        };
        assert_eq!(*haste, expected, "{file} of {own:?}: {told:?}");
    }
    e.shutdown().unwrap();
}

/// 032-1305. An edit of a module that very many tests import: the first ones run
/// for the edit, and the results of the others wait a little for each other.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn of_an_edit_that_reaches_very_many_only_the_first_results_wait_for_none() {
    const FILES: usize = 60;
    let (t, e) = project("gather-many", Node, 2, FILES);
    drop(e);
    t.write("shared.mjs", "export const n = 1;");
    for n in 0..FILES {
        let file = path(Node, n);
        let text = fs::read_to_string(t.0.join("repo").join(&file)).unwrap();
        t.write(&file, &format!("import './shared.mjs';\n{text}"));
    }
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.settled();
    let mut e = w.e;
    t.write("shared.mjs", "export const n = 2;");
    let end = Instant::now() + Duration::from_secs(120);
    let mut told = vec![];
    while told.len() < FILES || e.control().running {
        assert!(Instant::now() < end, "{told:?}");
        e.step(now(), 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(batch) = write {
                let files = batch.files.len();
                told.extend(std::iter::repeat_n(e.pending_haste(), files));
            }
            e.ack(token).unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    let count = |haste| told.iter().filter(|h| **h == haste).count();
    assert!(count(Haste::Now) > 0, "{told:?}");
    assert!(count(Haste::Soon) > FILES / 2, "{told:?}");
    assert_eq!(count(Haste::None), 0, "{told:?}");
    e.shutdown().unwrap();
}

/// 032-1034. While a file of a wait for many goes on, the results of the others
/// do not hurry: the scores for all of them are judged with the last. The one
/// file that another wait asks for hurries. A file has the place of one that
/// ended before that one is saved, so each is held until the earlier are told.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn of_many_named_files_the_last_result_hurries() {
    let (t, mut e) = project("gather-named", Node, 1, 9);
    e.gather_for(NONE, ROOM);
    (0..9).for_each(|n| hold(&t, n));
    let end = Instant::now() + Duration::from_secs(60);
    let step = |e: &mut WorktreeEngine, told: &mut Vec<(String, Haste)>| {
        assert!(Instant::now() < end, "{told:?}");
        e.step(now(), 1000).unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(batch) = write {
                told.push((batch.files[0].file.path.clone(), e.pending_haste()));
            }
            e.ack(token).unwrap();
        }
        std::thread::sleep(Duration::from_millis(3));
    };
    let mut told = vec![];
    while ran(&t).is_empty() {
        step(&mut e, &mut told);
    }
    let first = ran(&t)[0];
    let file = |n: usize| TestFileRef {
        project: "p".into(),
        path: path(Node, n),
    };
    // Six of the eight that wait for the slot. The other two run after them.
    let queued: Vec<_> = (0..9).filter(|n| *n != first).collect();
    let named: Vec<_> = queued[2..].iter().map(|n| file(*n)).collect();
    e.request(&named, now() + 60_000).unwrap();
    let one = file(queued[4]);
    let mut released = 0;
    while told.len() < 9 {
        if let Some(n) = ran(&t).get(told.len()).filter(|_| released == told.len()) {
            release(&t, *n);
            released += 1;
        }
        e.await_files(&[(one.clone(), String::new())]);
        step(&mut e, &mut told);
    }
    let of_wait = |path: &String| named.iter().any(|f| f.path == *path);
    let last = told.iter().rposition(|(path, _)| of_wait(path)).unwrap();
    assert_eq!(last, 6, "the named files go first: {told:?}");
    for (i, (path, haste)) in told.iter().enumerate() {
        let ends = i == last || *path == one.path;
        assert_eq!(*haste == Haste::Now, ends, "{path}: {told:?}");
    }
    e.shutdown().unwrap();
}

/// The end of `run --all`: nothing is left to start, so nothing waits.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_last_runs_do_not_wait() {
    let (t, mut w, four) = three_wait("gather-last", Node, 7);
    w.until("three results", |w| w.batches.len() == 3);
    for n in &four[..3] {
        assert_eq!(w.said(&path(Node, *n)), [PASS]);
    }
    end(t, w, Node);
}

/// One slot, and each run ends at once.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn only_so_many_runs_wait() {
    let (t, mut e) = project("gather-limit", Node, 1, 20);
    e.gather_for(LONG, ROOM);
    let mut w = Watched::new(e);
    let mut most = 0;
    w.until("a result", |w| {
        most = most.max(w.e.active_tiers().count());
        !w.batches.is_empty()
    });
    // Sixteen that ended, and the one that runs.
    assert!((16..=17).contains(&most), "{most}");
    end(t, w, Node);
}

/// Large reports are saved before another file starts. Three are there: others
/// have the places of those runs. A fourth ends and leaves a place free. Its
/// report can come later than the end of its process, but the place is taken
/// until then.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn no_run_starts_while_large_reports_wait() {
    let (t, mut w, four) = three_wait("gather-large", Node, 9);
    let hosts = w.e.status().hosts;
    release(&t, four[3]);
    until(|| children(&hosts) == 3);
    std::thread::sleep(Duration::from_millis(100));
    w.e.gather_for(LONG, 1);
    w.until("three results", |w| {
        let (tiers, saved) = (w.e.active_tiers().count(), w.batches.len());
        assert!(tiers + saved <= 7 || saved >= 3, "{tiers} beside {saved}");
        saved >= 3
    });
    end(t, w, Node);
}

/// Three have ended, and what one of them loaded changes before the look, or
/// has changed while it ran. The clock stands still, so no watch tells it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_whose_files_moved_is_thrown_away_and_the_others_stand() {
    for kit in [Node, Grows] {
        let (t, mut w, four) = three_wait("gather-moved", kit, 9);
        let clock = now();
        says(&t, kit, four[1], 2);
        w.e.gather_for(NONE, ROOM);
        until(|| {
            w.batches.extend(pump(&mut w.e, clock));
            four[..3].iter().all(|&n| !w.said(&path(kit, n)).is_empty())
        });
        for (at, &n) in four[..3].iter().enumerate() {
            let said = w.said(&path(kit, n));
            assert_eq!(said.contains(&PASS), at != 1, "{kit:?} {at}: {said:?}");
        }
        let changed = path(kit, four[1]);
        w.until("its next run", |w| w.said(&changed).contains(&FAIL));
        says(&t, kit, four[1], 1);
        w.e.reconcile();
        end(t, w, kit);
    }
}

/// The fourth ends when the look is done and the first result is written.
/// What changes after that look and before its own end is not in the look.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_run_that_ends_after_the_look_gets_a_look_of_its_own() {
    for kit in [Node, Grows] {
        let (t, mut w, four) = three_wait("gather-late", kit, 9);
        let clock = now();
        w.e.gather_for(NONE, ROOM);
        // Step by step, up to the first result, which is not saved yet.
        until(|| {
            w.e.step(clock, 1_000 + clock as i64).unwrap();
            match w.e.pending() {
                Some((_, Write::Results(_))) => true,
                Some((token, _)) => {
                    w.e.ack(token).unwrap();
                    false
                }
                None => false,
            }
        });
        let hosts = w.e.status().hosts;
        let running = children(&hosts);
        says(&t, kit, four[3], 2);
        release(&t, four[3]);
        until(|| children(&hosts) < running);
        let looks = w.e.judging_looks();
        let late = path(kit, four[3]);
        until(|| {
            w.batches.extend(pump(&mut w.e, clock));
            !w.said(&late).is_empty()
        });
        assert!(!w.said(&late).contains(&PASS), "{kit:?} {:?}", w.batches);
        assert!(w.e.judging_looks() > looks);
        for &n in &four[..3] {
            assert_eq!(w.said(&path(kit, n)), [PASS], "{kit:?}");
        }
        says(&t, kit, four[3], 1);
        w.e.reconcile();
        end(t, w, kit);
    }
}

/// The daemon is killed while three runs wait: they never happened.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn runs_that_wait_are_lost_with_the_daemon_and_run_again() {
    let (t, w, four) = three_wait("gather-killed", Node, 9);
    assert!(w.e.pending().is_none() && w.batches.is_empty());
    let known = |e: &WorktreeEngine| {
        let files = e.status().files.into_iter();
        files.filter(|f| f.known.is_some()).count()
    };
    assert_eq!(known(&w.e), 0);
    drop(w);
    says(&t, Node, four[0], 2);
    (0..9).for_each(|n| {
        let _ = fs::remove_file(t.0.join(format!("hold-{n}")));
    });
    let before = ran(&t).len();
    let mut w = Watched::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap());
    w.settled();
    assert_eq!(ran(&t).len() - before, 9);
    for n in 0..9 {
        let says = if n == four[0] { FAIL } else { PASS };
        assert_eq!(w.said(&path(Node, n)), [says]);
    }
    w.e.shutdown().unwrap();
}

/// What waits in one worktree says nothing to another.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn each_worktree_gathers_for_itself() {
    let (t, mut w, _) = three_wait("gather-here", Node, 9);
    let (other, e) = project("gather-there", Node, 4, 9);
    let mut there = Watched::new(e);
    there.until("the other one", |o| o.batches.len() == 9);
    keep_on(&mut w, 100);
    assert!(w.batches.is_empty(), "{:?}", w.batches);
    end(other, there, Node);
    end(t, w, Node);
}
