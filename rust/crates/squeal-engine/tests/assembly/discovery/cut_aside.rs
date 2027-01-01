//! 032-1076. An edit's own test is listed and run first, and the background run
//! that the edit cut waits aside meanwhile. The whole listing that follows
//! judges it. So what it had finished is saved, and nothing of it is weaker.
use super::busy::{self, busy_from, now, ready};
use super::*;
use crate::linked_folders::{npm, package};
use squeal_engine::{assembly::FileStatus, outcomes::FileOutcome};
use squeal_scheduler::capacity::{Admission, Capacity};
use squeal_store::repos::TestFileRef;

/// What was published and saved since the edit. The pool is asked after each
/// step, as the daemon does: a tier that takes a place there needs an offer.
pub(super) struct Seen {
    seat: Admission,
    /// Whether each list was a first part.
    pub parts: Vec<bool>,
    /// With the number of whole lists before it.
    saved: Vec<(usize, ResultBatch)>,
    /// How far the clock has jumped.
    pub later: u64,
}
impl Seen {
    pub fn new() -> Self {
        let pool = Capacity::new(8.try_into().unwrap(), 1.try_into().unwrap());
        Self {
            seat: pool.register().unwrap(),
            parts: vec![],
            saved: vec![],
            later: 0,
        }
    }
    /// What was seen so far does not count.
    pub fn forget(&mut self) {
        self.parts.clear();
        self.saved.clear();
    }
    fn wholes(&self) -> usize {
        self.parts.iter().filter(|part| !**part).count()
    }
    /// True: a list was published, and nothing else has happened since.
    fn step(&mut self, e: &mut WorktreeEngine) -> bool {
        let at = now() + self.later;
        let mut turn = self.seat.turn(at);
        let step = e.step_with(at, 1_000 + at as i64, |ask| turn.offer(ask), |_| {});
        turn.finish(e.charged_tiers());
        step.unwrap();
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        let listed = matches!(write, Write::Inventory(_));
        if listed {
            self.parts.push(e.partial_inventory());
        }
        if let Write::Results(batch) = write {
            self.saved.push((self.wholes(), batch.clone()));
        }
        e.ack(token).unwrap();
        self.seat.turn(at).interrupted(e.charged_tiers());
        listed
    }
    #[track_caller]
    pub fn until(&mut self, e: &mut WorktreeEngine, done: impl Fn(&Self, &WorktreeEngine) -> bool) {
        let start = Instant::now();
        while !done(self, e) {
            let (parts, status) = (&self.parts, || e.status());
            assert!(start.elapsed().as_secs() < 50, "{parts:?} {:?}", status());
            self.step(e);
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    /// The files of the cut run have results, and nothing else is left to do.
    /// The background rests for 20 s after a cut.
    fn rest(&mut self, t: &Scratch, e: &mut WorktreeEngine) {
        let _ = fs::remove_file(t.0.join("gate"));
        self.until(e, |_, e| {
            let c = e.control();
            let files = e.status().files;
            let done = |f: &FileStatus| match f.phase {
                None => !THEIRS
                    .iter()
                    .any(|n| f.file.path == format!("{n}.test.mjs")),
                Some(phase) => phase == Phase::Settled && f.current,
            };
            c.ready && !c.running && files.iter().all(done)
        });
    }
    pub fn change(&mut self, t: &Scratch, e: &mut WorktreeEngine, name: &str, text: &str) {
        let before = e.control().revision;
        t.write(name, text);
        self.until(e, |_, e| e.control().revision > before);
    }
    /// The files of each result.
    pub fn batches(&self) -> Vec<Vec<&str>> {
        let batches = self.saved.iter().map(|(_, b)| b.files.iter());
        batches
            .map(|files| files.map(|f| f.file.path.as_str()).collect())
            .collect()
    }
    /// The end of the run that was cut.
    fn cut(&self) -> Option<&(usize, ResultBatch)> {
        self.saved.iter().find(|(_, b)| b.end == End::Cancelled)
    }
    /// Each result that counts, with the number of whole lists before it.
    pub fn of<'a>(&'a self, name: &'a str) -> impl Iterator<Item = (usize, &'a FileOutcome)> {
        self.saved.iter().flat_map(move |(wholes, b)| {
            let files = b.files.iter().filter(move |f| {
                f.file.path == format!("{name}.test.mjs") && f.decision == Decision::Accepted
            });
            files.map(|f| (*wholes, f))
        })
    }
    pub fn runs(&self, name: &str) -> usize {
        self.of(name).count()
    }
}

const THEIRS: [&str; 4] = ["leaf", "other", "bad", "slow"];
const OTHERS: [&str; 5] = ["r0", "r1", "r2", "r3", "r4"];

fn quick(imports: &str, name: &str) -> String {
    format!(
        "import {{it}} from 'vitest';import {{appendFileSync}} from 'node:fs';{imports}
it('x',()=>appendFileSync('../did-{name}','x'));"
    )
}
pub(super) fn did(t: &Scratch, name: &str) -> usize {
    fs::read_to_string(t.0.join(format!("did-{name}"))).map_or(0, |s| s.len())
}

/// More tests than a first part has room for load `y.mjs`, as `other` does.
pub(super) fn start_files(
    name: &str,
    seed: impl FnOnce(&Scratch) -> Seed,
) -> (Scratch, WorktreeEngine) {
    let t = Scratch::new(name);
    let mut reg = t.reg();
    reg.whole_listing = 0;
    let e = busy_from(&t, reg, r#"{"coverage":{"enabled":false}}"#, seed(&t));
    t.write("y.mjs", "export default 1;");
    t.write("other.test.mjs", &quick("import './y.mjs';", "other"));
    let bad = quick("", "bad").replace("'x'))", "'x')||expect(1).toBe(2))");
    t.write(
        "bad.test.mjs",
        &bad.replace("import {it}", "import {it,expect}"),
    );
    for name in OTHERS {
        t.write(
            &format!("{name}.test.mjs"),
            &quick("import './y.mjs';", name),
        );
    }
    (t, e)
}

/// `leaf`, `other` and `bad` have ended in the open run, and `slow` has not.
fn start(name: &str, prepare: fn(&Scratch)) -> (Scratch, WorktreeEngine, Seen) {
    let (t, mut e) = start_files(name, |_| Seed::default());
    prepare(&t);
    ready(&mut e);
    let files = e.status().files.into_iter().map(|f| f.file);
    let theirs = THEIRS.map(|n| format!("{n}.test.mjs"));
    let files: Vec<_> = files.filter(|f| theirs.contains(&f.path)).collect();
    assert_eq!(files.len(), 4);
    e.request_backlog(&files).unwrap();
    let mut seen = Seen::new();
    seen.until(&mut e, |_, _| {
        t.0.join("entered").exists() && did(&t, "other") == 1 && did(&t, "bad") == 1
    });
    let end = Instant::now() + Duration::from_millis(500);
    seen.until(&mut e, |_, _| Instant::now() >= end);
    assert_eq!(e.active_tiers().count(), 1);
    (t, e, seen)
}

/// The edit has cut the run, and its first part is published.
fn aside(name: &str) -> (Scratch, WorktreeEngine, Seen) {
    aside_with(name, |_| ())
}
fn aside_with(name: &str, prepare: fn(&Scratch)) -> (Scratch, WorktreeEngine, Seen) {
    let (t, mut e, mut seen) = start(name, prepare);
    t.write("leaf.mjs", "export default 2;");
    seen.until(&mut e, |seen, _| !seen.parts.is_empty());
    assert_eq!(seen.parts, [true]);
    (t, e, seen)
}

/// A first part knows nothing of the files that wait. A change that reaches
/// them counts all the same, also one that is taken back.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_change_meanwhile_reaches_the_files_of_the_run_aside() {
    for back in [true, false] {
        let (t, mut e, mut seen) = aside(&format!("aside-change-{back}"));
        seen.change(&t, &mut e, "y.mjs", "export default 2;");
        if back {
            seen.change(&t, &mut e, "y.mjs", "export default 1;");
        }
        assert_eq!(seen.wholes(), 0, "{:?}", seen.parts);
        seen.rest(&t, &mut e);
        let (_, cut) = seen.cut().unwrap();
        let of = |name: &str| {
            let name = format!("{name}.test.mjs");
            cut.files.iter().find(|f| f.file.path == name).unwrap()
        };
        assert_ne!(of("other").decision, Decision::Accepted, "{back}");
        assert_eq!(of("bad").decision, Decision::Accepted, "{back}");
        assert_eq!((seen.runs("other"), did(&t, "other")), (1, 2), "{back}");
        e.shutdown().unwrap();
    }
}

/// `other` and more tests than a first part has room for.
fn declared(t: &Scratch) {
    let tests = OTHERS.iter().chain(&["other"]);
    let inputs: Vec<_> = tests
        .map(|name| format!(r#""{name}.test.mjs":["*.flag"]"#))
        .collect();
    let inputs = inputs.join(",");
    let text = format!(r#"{{"coverage":{{"enabled":false}},"inputs":{{{inputs}}}}}"#);
    t.write("squeal.config.json", &text);
}

/// A declared input that comes and goes leaves the key as it was, and no input
/// of the run has moved. Only what the change reached bars the result.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_declared_file_that_comes_and_goes_while_the_run_waits_aside() {
    let (t, mut e, mut seen) = aside_with("aside-declared", declared);
    seen.change(&t, &mut e, "a.flag", "");
    let before = e.control().revision;
    fs::remove_file(t.0.join("repo/a.flag")).unwrap();
    seen.until(&mut e, |_, e| e.control().revision > before);
    assert_eq!(seen.wholes(), 0, "{:?}", seen.parts);
    seen.rest(&t, &mut e);
    let (_, cut) = seen.cut().unwrap();
    let of = |name: &str| cut.files.iter().find(|f| f.file.path == name).unwrap();
    assert_ne!(of("other.test.mjs").decision, Decision::Accepted);
    assert_eq!(of("bad.test.mjs").decision, Decision::Accepted);
    assert_eq!((seen.runs("other"), did(&t, "other")), (1, 2));
    e.shutdown().unwrap();
}

/// The run aside ended before the request, so its result is no answer to it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_retry_is_not_answered_by_the_run_aside() {
    let (t, mut e, mut seen) = aside("aside-retry");
    let file = |e: &WorktreeEngine| busy::file(e, "other.test.mjs").file;
    let all = |e: &mut WorktreeEngine| e.status().files.len();
    // Nobody can ask while only a first part is listed.
    let other = TestFileRef::new("", "other.test.mjs".to_owned());
    let early = e.request_live_forced(&[other]).unwrap_err();
    assert_eq!(early.kind(), std::io::ErrorKind::WouldBlock);
    while !(seen.step(&mut e) && seen.wholes() == 1) {
        std::thread::sleep(Duration::from_millis(2));
    }
    assert_eq!(all(&mut e), 9);
    let other = file(&e);
    e.request_live_forced(&[other]).unwrap();
    seen.rest(&t, &mut e);
    let (_, cut) = seen.cut().unwrap();
    let answer: Vec<_> = seen.of("other").collect();
    assert_eq!((answer.len(), did(&t, "other")), (1, 2));
    let saved = |f: &&FileOutcome| f.decision == Decision::Accepted;
    let saved: Vec<_> = cut.files.iter().filter(saved).collect();
    assert!(saved.iter().all(|f| f.file.path == "bad.test.mjs"));
    e.shutdown().unwrap();
}

/// The failure among its files is told once, after the whole list.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn what_the_cut_run_had_finished_is_saved_after_the_edits_own_test() {
    let (t, mut e, mut seen) = aside("aside-saved");
    seen.until(&mut e, |seen, _| seen.cut().is_some());
    let leaf: Vec<_> = seen.of("leaf").collect();
    assert_eq!((leaf.len(), leaf[0].0), (1, 0));
    assert_eq!(leaf[0].1.states[0].outcome, Outcome::Fail);
    assert_eq!(seen.parts, [true, false]);
    for name in ["other", "bad"] {
        let saved: Vec<_> = seen.of(name).map(|(wholes, _)| wholes).collect();
        assert_eq!(saved, [1], "{name}");
    }
    seen.rest(&t, &mut e);
    assert_eq!(did(&t, "other"), 1);
    let news = seen.of("bad").filter(|(_, f)| !f.transitions.is_empty());
    assert_eq!((news.count(), did(&t, "bad")), (1, 1));
    e.shutdown().unwrap();
}

/// Each edit has its first part, and one whole list judges the run.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn the_run_waits_for_a_second_edit_too() {
    let (t, mut e, mut seen) = aside("aside-second");
    seen.until(&mut e, |seen, _| seen.runs("leaf") == 1);
    seen.change(&t, &mut e, "leaf.mjs", "export default 1;");
    seen.until(&mut e, |seen, _| seen.cut().is_some());
    let leaf: Vec<_> = seen.of("leaf").map(|(wholes, _)| wholes).collect();
    assert_eq!(leaf, [0, 0]);
    assert_eq!(seen.parts, [true, true, false]);
    assert_eq!((seen.runs("other"), did(&t, "other")), (1, 1));
    e.shutdown().unwrap();
}

/// Edits that never stop. The run is given up, and its files run again.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_run_does_not_wait_aside_for_ever() {
    let (t, mut e, mut seen) = aside("aside-bound");
    let mut edits = 0;
    while seen.cut().is_none() {
        edits += 1;
        assert!(edits < 12, "{:?}", seen.parts);
        let lists = seen.parts.len();
        let text = format!("export default 1;//{edits}");
        seen.change(&t, &mut e, "leaf.mjs", &text);
        seen.until(&mut e, |seen, _| {
            seen.parts.len() > lists || seen.cut().is_some()
        });
    }
    assert!(edits > 2, "{edits}");
    assert_eq!(seen.wholes(), 0);
    let (_, cut) = seen.cut().unwrap();
    assert!(cut.files.iter().all(|f| f.decision != Decision::Accepted));
    seen.rest(&t, &mut e);
    assert_eq!((seen.runs("other"), did(&t, "other")), (1, 2));
    e.shutdown().unwrap();
}

/// A checkout moves an input of a file that waits, and a file comes and goes.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_checkout_while_the_run_waits_aside() {
    let (t, mut e, mut seen) = aside("aside-checkout");
    let before = e.control().revision;
    for n in 0..12 {
        t.write(&format!("lib{n}.mjs"), "export default 1;");
    }
    t.write("y.mjs", "export default 3;");
    seen.until(&mut e, |_, e| e.control().revision > before);
    let before = e.control().revision;
    fs::remove_file(t.0.join("repo/lib0.mjs")).unwrap();
    seen.until(&mut e, |_, e| e.control().revision > before);
    seen.rest(&t, &mut e);
    let (_, cut) = seen.cut().unwrap();
    let other = |f: &&FileOutcome| f.file.path == "other.test.mjs";
    let other = cut.files.iter().find(other).unwrap();
    assert_ne!(other.decision, Decision::Accepted);
    assert_eq!((seen.runs("other"), did(&t, "other")), (1, 2));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn new_settings_while_the_run_waits_aside_lose_no_file() {
    let (t, mut e, mut seen) = aside("aside-settings");
    let settings = r#"{"coverage":{"enabled":false},"runner":{"tierSize":3}}"#;
    seen.change(&t, &mut e, "squeal.config.json", settings);
    seen.rest(&t, &mut e);
    for name in THEIRS {
        assert!(seen.runs(name) > 0, "{name}");
    }
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_stop_owes_the_files_of_the_run_aside() {
    let (_t, e, _) = aside("aside-stop");
    let owed = e.handover();
    for name in ["other", "bad", "slow"] {
        let path = format!("{name}.test.mjs");
        assert!(owed.claimed.iter().any(|c| c.file.path == path), "{name}");
    }
    e.shutdown().unwrap();
}

/// `other` loads a package that is a link to a folder outside.
fn linked(t: &Scratch) {
    let modules = t.0.join("repo/node_modules");
    // Beside the repository, so that npm's record is whole.
    let vitest = fs::read_link(modules.join("vitest")).unwrap();
    fs::remove_file(modules.join("vitest")).unwrap();
    fs::create_dir(t.0.join("node_modules")).unwrap();
    std::os::unix::fs::symlink(vitest, t.0.join("node_modules/vitest")).unwrap();
    package(&t.0.join("dep"), "dep", "export default 1;");
    npm(&t.0.join("repo"), "dep");
    t.write("other.test.mjs", &quick("import 'dep';", "other"));
}

/// Somebody tries something in the linked folder and takes it back.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_linked_folder_that_moves_while_the_run_waits_aside() {
    let (t, mut e, mut seen) = aside_with("aside-linked", linked);
    let index = t.0.join("dep/index.js");
    for text in ["export default 2;", "export default 1;"] {
        fs::write(&index, text).unwrap();
        let start = Instant::now();
        seen.until(&mut e, |_, _| start.elapsed() > Duration::from_secs(2));
    }
    seen.rest(&t, &mut e);
    let (_, cut) = seen.cut().unwrap();
    let decision = |name: &str| {
        let file = cut.files.iter().find(|f| f.file.path == name);
        file.unwrap().decision
    };
    assert_ne!(decision("other.test.mjs"), Decision::Accepted);
    assert!(did(&t, "other") > 1);
    e.shutdown().unwrap();
}
