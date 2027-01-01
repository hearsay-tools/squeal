//! 032-551: tiers of different lanes, and an edit beside a slot, run at once.
//! Every run settles exactly once, whatever happens meanwhile.
use super::discovery::busy::{alive, now};
use super::*;
use squeal_scheduler::{Ask, Grant};
use std::collections::BTreeSet;

/// One Vitest project (`*.spec.mjs`) and one node:test project (`*.test.mjs`).
pub(crate) fn both(name: &str, settings: &str) -> Scratch {
    let t = Scratch::new(name);
    discovery::install(&t);
    t.write(
        "squeal.config.json",
        &format!(
            r#"{{"nodeTest":[{{"name":"node","include":["**/*.test.mjs"]}}],"baseline":{{"onStart":"lookup-then-run-missing"}},"coverage":{{"enabled":false}}{settings}}}"#
        ),
    );
    t.write(
        "vitest.config.mjs",
        "import {appendFileSync} from 'node:fs';\nappendFileSync('../starts', `${process.pid}\\n`);\nexport default {test:{cache:false,include:['*.spec.mjs'],maxWorkers:2}};",
    );
    t
}
/// A file of either runner that imports `<name>.mjs`, says that it runs, and
/// goes on once `hold-<name>` is gone. It passes while the import is 1.
pub(crate) fn file(t: &Scratch, path: &str) {
    let (name, rest) = path.split_once('.').unwrap();
    let runner = if rest.starts_with("spec") {
        "import {it} from 'vitest';const run=(f)=>it('works',{timeout:60000},f);"
    } else {
        "import test from 'node:test';const run=(f)=>test('works',f);"
    };
    let at = |f: &str| squeal_json::Value::from(t.0.join(f).to_str().unwrap()).to_string();
    t.write(&format!("{name}.mjs"), "export default 1;");
    t.write(
        path,
        &format!(
            "{runner}import n from './{name}.mjs';import fs from 'node:fs';
run(async()=>{{fs.appendFileSync({},'{name}\\n');
for(let i=0;i<6000&&fs.existsSync({});++i)await new Promise(r=>setTimeout(r,5));
if(n!==1)throw Error('wrong');}});",
            at("ran"),
            at(&format!("hold-{name}")),
        ),
    );
}
pub(crate) fn hold(t: &Scratch, names: &[&str]) {
    for name in names {
        fs::write(t.0.join(format!("hold-{name}")), "").unwrap();
    }
}
pub(crate) fn release(t: &Scratch, name: &str) {
    fs::remove_file(t.0.join(format!("hold-{name}"))).unwrap();
}
/// The files that began to run, in order.
pub(crate) fn ran(t: &Scratch) -> Vec<String> {
    let text = fs::read_to_string(t.0.join("ran")).unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}
fn open(e: &WorktreeEngine) -> usize {
    e.active_tiers().count()
}

/// The engine with every result batch it wrote.
pub(crate) struct Watched {
    pub e: WorktreeEngine,
    pub batches: Vec<ResultBatch>,
}
impl Watched {
    pub fn new(e: WorktreeEngine) -> Self {
        Self { e, batches: vec![] }
    }
    fn start(t: &Scratch) -> Self {
        Self::new(WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap())
    }
    pub fn until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let end = Instant::now() + Duration::from_secs(20);
        while !done(self) {
            self.batches.extend(pump(&mut self.e, now()));
            assert!(
                Instant::now() < end,
                "{what}: {:?}\n{:?}",
                self.e.status(),
                self.batches
            );
            std::thread::sleep(Duration::from_millis(3));
        }
    }
    /// Until all of these run at once, and nothing else.
    fn running(&mut self, t: &Scratch, names: &[&str]) {
        let names: BTreeSet<_> = names.iter().map(|n| n.to_string()).collect();
        self.until("running", |w| {
            open(&w.e) == names.len() && ran(t).into_iter().collect::<BTreeSet<_>>() == names
        });
    }
    /// What each run said of this file, in the order the runs ended.
    pub fn said(&self, path: &str) -> Vec<(Decision, Option<Outcome>)> {
        self.batches
            .iter()
            .flat_map(|b| &b.files)
            .filter(|f| f.file.path == path)
            .map(|f| (f.decision, f.states.first().map(|s| s.outcome)))
            .collect()
    }
    pub fn settled(&mut self) {
        self.until("settled", |w| {
            let c = w.e.control();
            c.ready && !c.running && w.e.status().files.iter().all(|f| f.current)
        });
        self.once();
    }
    /// No run has two results.
    pub fn once(&self) {
        let runs: BTreeSet<_> = self.batches.iter().map(|b| b.seq).collect();
        assert_eq!(runs.len(), self.batches.len(), "{:?}", self.batches);
    }
}
pub(crate) const PASS: (Decision, Option<Outcome>) = (Decision::Accepted, Some(Outcome::Pass));
pub(crate) const FAIL: (Decision, Option<Outcome>) = (Decision::Accepted, Some(Outcome::Fail));

/// Both lanes hold a run each.
fn two(name: &str) -> (Scratch, Watched) {
    let t = both(name, "");
    file(&t, "a.test.mjs");
    file(&t, "v.spec.mjs");
    hold(&t, &["a", "v"]);
    let mut w = Watched::start(&t);
    w.running(&t, &["a", "v"]);
    assert!(w.batches.is_empty());
    (t, w)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn two_lanes_at_once_end_in_either_order() {
    for order in [["a", "v"], ["v", "a"]] {
        let (t, mut w) = two("lanes-order");
        let path = |name| {
            if name == "a" {
                "a.test.mjs"
            } else {
                "v.spec.mjs"
            }
        };
        for (n, name) in order.into_iter().enumerate() {
            release(&t, name);
            w.until("ended", |w| !w.said(path(name)).is_empty());
            assert_eq!(w.said(path(name)), [PASS], "{order:?}");
            assert_eq!(open(&w.e), 1 - n, "{order:?}");
        }
        w.settled();
        assert_eq!(w.batches.len(), 2);
        assert_eq!(ran(&t).len(), 2, "each file ran once");
        w.e.shutdown().unwrap();
    }
}

/// Outcome 1. The run in the other lane goes on, and its result still counts.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_meanwhile_does_not_wait_for_another_lane() {
    for (edited, other) in [("a.test.mjs", "v.spec.mjs"), ("v.spec.mjs", "a.test.mjs")] {
        let t = both("lanes-edit", "");
        file(&t, "a.test.mjs");
        file(&t, "v.spec.mjs");
        hold(&t, &[&other[..1]]);
        let mut w = Watched::start(&t);
        w.until("first", |w| {
            w.said(edited) == [PASS] && ran(&t).len() == 2 && w.e.control().ready
        });
        let held = w.e.active_tier().unwrap().id;
        t.write(&format!("{}.mjs", &edited[..1]), "export default 2;");
        w.until("the edit", |w| w.said(edited).len() == 2);
        assert_eq!(w.said(edited), [PASS, FAIL]);
        assert_eq!(w.e.active_tiers().map(|t| t.id).collect::<Vec<_>>(), [held]);
        assert!(w.said(other).is_empty());
        release(&t, &other[..1]);
        w.settled();
        assert_eq!(w.said(other), [PASS], "the held run is not repeated");
        assert_eq!(ran(&t).len(), 3);
        w.e.shutdown().unwrap();
    }
}

/// An edit of one running file and the withdrawal of the other one.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_and_a_withdrawal_while_two_run() {
    for (edited, gone) in [("a.test.mjs", "v.spec.mjs"), ("v.spec.mjs", "a.test.mjs")] {
        let (t, mut w) = two("lanes-withdraw");
        t.write(&format!("{}.mjs", &edited[..1]), "export default 2;");
        fs::remove_file(t.0.join("repo").join(gone)).unwrap();
        w.until("listed", |w| {
            w.e.status().files.iter().all(|f| f.file.path != gone)
        });
        for name in ["a", "v"] {
            release(&t, name);
        }
        w.settled();
        assert!(
            w.said(gone).iter().all(|s| s.0 != Decision::Accepted),
            "{:?}",
            w.batches
        );
        let said = w.said(edited);
        assert_eq!(said.last(), Some(&FAIL), "{said:?}");
        assert!(
            said[..said.len() - 1]
                .iter()
                .all(|s| s.0 != Decision::Accepted)
        );
        w.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_host_lost_beside_another_run_loses_only_its_own() {
    let (t, mut w) = two("lanes-lost");
    let vitest: i64 = fs::read_to_string(t.0.join("starts"))
        .unwrap()
        .trim()
        .parse()
        .unwrap();
    let other =
        w.e.status()
            .hosts
            .into_iter()
            .find(|p| *p != vitest)
            .unwrap();
    assert!(
        std::process::Command::new("/bin/kill")
            .args(["-9", &vitest.to_string()])
            .status()
            .unwrap()
            .success()
    );
    w.until("lost", |w| !w.said("v.spec.mjs").is_empty());
    assert_ne!(w.said("v.spec.mjs")[0].0, Decision::Accepted);
    assert!(w.said("a.test.mjs").is_empty());
    release(&t, "v");
    w.until("again", |w| w.said("v.spec.mjs").last() == Some(&PASS));
    assert!(alive(other));
    assert!(w.said("a.test.mjs").is_empty());
    release(&t, "a");
    w.settled();
    assert_eq!(w.said("a.test.mjs"), [PASS]);
    assert_eq!(w.said("v.spec.mjs").len(), 2, "{:?}", w.batches);
    w.e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_stop_while_two_run_settles_both() {
    let (t, mut w) = two("lanes-stop");
    w.e.hold_until(Some(u64::MAX));
    w.e.cancel().unwrap();
    w.until("stopped", |w| open(&w.e) == 0);
    assert_eq!(w.batches.len(), 2, "{:?}", w.batches);
    w.once();
    assert!(w.batches.iter().all(|b| b.end == End::Cancelled));
    // The pause ends, and both files run again.
    for name in ["a", "v"] {
        release(&t, name);
    }
    w.e.hold_until(None);
    w.settled();
    for path in ["a.test.mjs", "v.spec.mjs"] {
        assert_eq!(w.said(path).last(), Some(&PASS));
    }
    w.e.shutdown().unwrap();
}

/// A daemon that ends while two run leaves no process behind.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_shutdown_while_two_run_ends_both_hosts() {
    let (_t, w) = two("lanes-shutdown");
    let hosts = w.e.status().hosts;
    assert_eq!(hosts.len(), 2);
    w.e.shutdown().unwrap();
    until(|| !hosts.iter().any(|p| alive(*p)));
}

/// New settings while two run: both were sent under the old ones.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_reload_while_two_run_settles_both() {
    let (t, mut w) = two("lanes-reload");
    let config = fs::read_to_string(t.0.join("repo/squeal.config.json")).unwrap();
    t.write(
        "squeal.config.json",
        &config.replace("\"coverage\"", "\"runner\":{\"tierSize\":3},\"coverage\""),
    );
    let before = w.e.status().revision;
    w.until("seen", |w| {
        w.e.status().revision > before || !w.batches.is_empty()
    });
    for name in ["a", "v"] {
        release(&t, name);
    }
    w.settled();
    for path in ["a.test.mjs", "v.spec.mjs"] {
        assert_eq!(w.said(path).last(), Some(&PASS));
    }
    w.e.shutdown().unwrap();
}

/// Outcome 2, and 032-602. A lane fills `tierSize` backlog slots on this
/// machine too, as far as it gets grants, and an edit runs beside them. The
/// remote counterpart is `remote/routing/lanes.rs`.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_local_lane_fills_its_slots_and_an_edit_meanwhile_runs_beside_them() {
    let t = both("lanes-slots", r#","runner":{"tierSize":2}"#);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    for path in ["b.test.mjs", "c.test.mjs", "d.test.mjs", "e.test.mjs"] {
        file(&t, path);
    }
    hold(&t, &["b", "c", "d"]);
    let mut w = Watched::start(&t);
    w.until("two slots", |_| ran(&t).len() == 2);
    let end = Instant::now() + Duration::from_millis(300);
    w.until("no third", |_| Instant::now() > end);
    assert_eq!(open(&w.e), 2, "{:?}", ran(&t));
    let first = ran(&t);
    let held: Vec<_> = w.e.active_tiers().map(|t| t.id).collect();
    // `e` is the last in the queue. As an edit it starts beside the slots.
    assert!(!first.contains(&"e".into()));
    t.write("e.mjs", "export default 2;");
    w.until("the edit", |w| !w.said("e.test.mjs").is_empty());
    assert_eq!(w.said("e.test.mjs"), [FAIL]);
    let open: Vec<_> = w.e.active_tiers().map(|t| t.id).collect();
    assert_eq!(open, held, "the slots go on");
    assert_eq!(w.batches.len(), 1);
    for name in ["b", "c", "d"] {
        release(&t, name);
    }
    w.settled();
    for path in ["b.test.mjs", "c.test.mjs", "d.test.mjs"] {
        assert_eq!(w.said(path), [PASS]);
    }
    assert_eq!(ran(&t).len(), 4);
    assert_eq!(w.e.status().hosts.len(), 2, "one session per project");
    w.e.shutdown().unwrap();
}

/// 032-602. A refused plan stands for 25 ms while a run is polled more often.
/// Each step in between says that the request still holds.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_step_that_keeps_a_refused_plan_says_so() {
    let t = both("lanes-kept", r#","runner":{"tierSize":2}"#);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    for path in ["b.test.mjs", "c.test.mjs"] {
        file(&t, path);
    }
    hold(&t, &["b", "c"]);
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    // One step at `at`: how often it asked, and whether it says that a
    // request of an earlier one stands. Only the first run is granted.
    let step = |e: &mut WorktreeEngine, at: u64, free: usize| {
        let (mut asked, taken) = (0, open(e));
        let grant = |ask: Ask| {
            asked += 1;
            let wait = taken >= free;
            let workers = if wait { 0 } else { ask.want };
            Some(Grant {
                wait,
                ..Grant::local(workers)
            })
        };
        e.step_with(at, 1_000 + at as i64, grant, |_| {}).unwrap();
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
        (asked, e.kept_ask())
    };
    until(|| {
        assert!(!step(&mut e, now(), 1).1 || open(&e) == 1);
        ran(&t).len() == 1
    });
    let mut at = now() + 25;
    until(|| {
        at += 25;
        step(&mut e, at, 1).0 > 0
    });
    assert_eq!(step(&mut e, at + 5, 1), (0, true));
    assert_eq!(step(&mut e, at + 24, 1), (0, true));
    assert_eq!(step(&mut e, at + 25, 1), (1, false));
    assert_eq!(step(&mut e, at + 50, 2), (1, false));
    assert_eq!(open(&e), 2);
    assert!(!step(&mut e, at + 51, 2).1, "nothing waits any more");
    for name in ["b", "c"] {
        release(&t, name);
    }
    e.shutdown().unwrap();
}

/// 032-1401. A worktree that waits for the pool asks at each step, as before,
/// but plans its queue once for the same question. An edit still starts at
/// once, and room starts a run at the step that finds it.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_waiting_worktree_asks_each_time_and_plans_once() {
    let t = both("lanes-refused", r#","runner":{"tierSize":2}"#);
    for path in ["a.test.mjs", "b.test.mjs", "c.test.mjs"] {
        file(&t, path);
    }
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    let step = |e: &mut WorktreeEngine, at: u64, room: bool| {
        let mut asked = 0;
        let grant = |ask: Ask| {
            asked += 1;
            room.then(|| Grant::local(ask.want))
        };
        e.step_with(at, 1_000 + at as i64, grant, |_| {}).unwrap();
        if let Some((token, _)) = e.pending() {
            e.ack(token).unwrap();
        }
        asked
    };
    until(|| step(&mut e, now(), false) > 0);
    let wait = |e: &mut WorktreeEngine, from: u64| {
        let before = e.plans();
        for n in 1..=40 {
            assert!(step(e, from + n * 25, false) > 0, "the pool still hears it");
        }
        (from + 1_000, e.plans() - before)
    };
    let (at, plans) = wait(&mut e, now());
    assert!(plans <= 1, "{plans} plans in a second");
    // Nothing new to plan, and still no moment to close the hosts.
    assert!(!e.quiet().unwrap());
    assert_eq!(wait(&mut e, at).1, 1, "after two seconds it looks itself");
    fs::write(
        t.0.join("repo/a.test.mjs"),
        fs::read_to_string(t.0.join("repo/a.test.mjs")).unwrap() + "// edited\n",
    )
    .unwrap();
    // An edit's run needs no grant, so it starts although there is no room.
    let mut at = at + 1_000;
    until(|| {
        at += 25;
        step(&mut e, at, false);
        open(&e) == 1
    });
    until(|| {
        at += 25;
        step(&mut e, at, false);
        open(&e) == 0
    });
    assert!(step(&mut e, at + 25, false) > 0);
    assert!(step(&mut e, at + 50, true) > 0);
    assert_eq!(open(&e), 1, "the first step with room starts the next run");
    e.shutdown().unwrap();
}

/// 032-602. Several runs can have ended by the time that an edit is listed.
/// Each result is saved on its own, so the edit starts before the first.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn an_edit_starts_before_the_runs_that_ended_are_saved() {
    let t = both("lanes-first", r#","runner":{"tierSize":2}"#);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    for path in ["b.test.mjs", "c.test.mjs", "d.test.mjs"] {
        file(&t, path);
    }
    hold(&t, &["b", "c", "d"]);
    let mut w = Watched::start(&t);
    w.until("two slots", |_| ran(&t).len() == 2);
    let mut first = ran(&t);
    first.sort();
    let names = ["b", "c", "d"].map(str::to_owned);
    let last = names.iter().find(|n| !first.contains(n)).unwrap().as_str();
    // Both end and the third file changes while the engine looks away.
    for name in &first {
        release(&t, name);
    }
    let hosts = w.e.status().hosts;
    until(|| contract::children(&hosts) == 0);
    t.write(&format!("{last}.mjs"), "export default 2;");
    // The next step looks. A watch that is late would let the file start as a
    // waiting one first, in the place of a run that ended.
    w.e.reconcile();
    let edit = |w: &Watched| {
        w.e.active_tiers()
            .any(|t| t.kind == squeal_scheduler::Kind::Edit)
    };
    w.until("the edit", edit);
    assert!(w.batches.is_empty(), "{:?}", w.batches);
    release(&t, last);
    w.settled();
    assert_eq!(w.said(&format!("{last}.test.mjs")), [FAIL]);
    for name in &first {
        assert_eq!(w.said(&format!("{name}.test.mjs")), [PASS]);
    }
    assert_eq!(ran(&t).len(), 3);
    w.e.shutdown().unwrap();
}

/// The setting that asks for one background run at a time holds.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_tier_size_of_one_runs_one_file_at_a_time() {
    let t = both("lanes-one", r#","runner":{"tierSize":1}"#);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    let names = ["b", "c", "d"];
    for name in names {
        file(&t, &format!("{name}.test.mjs"));
    }
    hold(&t, &names);
    let mut w = Watched::start(&t);
    for n in 1..=names.len() {
        w.until("the next", |_| ran(&t).len() == n);
        let end = Instant::now() + Duration::from_millis(300);
        w.until("time", |w| {
            assert_eq!((ran(&t).len(), w.e.control().executing), (n, true));
            Instant::now() > end
        });
        release(&t, &ran(&t)[n - 1]);
    }
    w.settled();
    w.e.shutdown().unwrap();
}

/// 032-602. A waiting file starts once a run has ended, before that is saved.
#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn a_waiting_file_starts_before_the_run_that_ended_is_saved() {
    let t = both("lanes-refill", r#","runner":{"tierSize":2}"#);
    fs::remove_file(t.0.join("repo/a.test.mjs")).unwrap();
    for path in ["b.test.mjs", "c.test.mjs", "d.test.mjs"] {
        file(&t, path);
    }
    hold(&t, &["b", "c", "d"]);
    let mut w = Watched::start(&t);
    w.until("two slots", |_| ran(&t).len() == 2);
    release(&t, &ran(&t)[0]);
    w.until("a third tier", |w| open(&w.e) == 3);
    assert!(w.batches.is_empty(), "{:?}", w.batches);
    assert_eq!(w.e.charged_tiers().count(), 2, "the ended one has no place");
    w.until("the third file", |_| ran(&t).len() == 3);
    for name in &ran(&t)[1..] {
        release(&t, name);
    }
    w.settled();
    for name in ["b", "c", "d"] {
        assert_eq!(w.said(&format!("{name}.test.mjs")), [PASS]);
    }
    w.e.shutdown().unwrap();
}
