//! 032-551 B1: the background slots of a lane whose remote machine is lost.
//! This machine keeps one slot per lane, so the others wait in the queue.
use super::*;
use crate::lanes::{PASS, both};
use squeal_engine::assembly::Handover;

const NODE: [&str; 3] = ["a.test.mjs", "b.test.mjs", "c.test.mjs"];

pub(super) struct Lost {
    pub(super) t: Scratch,
    pub(super) o: Owner,
    pub(super) e: WorktreeEngine,
    batches: Vec<ResultBatch>,
    /// The most local slots that background runs held at once.
    most: usize,
    /// As `most`, with the runs that have no permit.
    pub(super) load: usize,
}
impl Lost {
    /// Every file's run waits on the remote machine, in slots of node:test
    /// and in Vitest's lane.
    fn new(name: &str, files: &[&str], tier_size: usize) -> Self {
        Self::with(name, files, tier_size, array![])
    }
    /// The remote machine fails the `refused` files as outside Git.
    fn with(name: &str, files: &[&str], tier_size: usize, refused: Value) -> Self {
        let settings = format!(r#","runner":{{"tierSize":{tier_size}}}"#);
        let mut w = Self::start(name, files, &settings, refused);
        w.until("the remote runs", |w| w.opened().len() == files.len());
        assert_eq!(w.o.usage(), usage(0, 0));
        w
    }
    pub(super) fn start(name: &str, files: &[&str], settings: &str, refused: Value) -> Self {
        let t = both(name, settings);
        fs::write(t.0.join("local-peer"), "").unwrap();
        for path in files {
            t.write(path, "export default 1;");
            fs::write(t.0.join(format!("hold-run-{path}")), "").unwrap();
        }
        let o = Owner::new(4);
        let listed: Vec<_> = files.iter().map(|f| Value::from(*f)).collect();
        let peer = object! {"split"=>true,"files"=>listed,"notRepo"=>refused};
        let e = with_capacity(&t, lane("box", "local"), peer, Some(&o.seat));
        e.wake_remote(true).unwrap();
        Self {
            t,
            o,
            e,
            batches: vec![],
            most: 0,
            load: 0,
        }
    }
    pub(super) fn most(&self) -> usize {
        self.most
    }
    pub(super) fn batches(&self) -> &[ResultBatch] {
        &self.batches
    }
    fn step(&mut self) {
        self.batches.extend(self.o.step(&mut self.e));
        let now = self.o.usage();
        self.most = self.most.max(now.local);
        self.load = self.load.max(now.local + now.unleased);
    }
    pub(super) fn until(&mut self, what: &str, mut done: impl FnMut(&Self) -> bool) {
        let end = std::time::Instant::now() + Duration::from_secs(20);
        while !done(self) {
            self.step();
            assert!(
                std::time::Instant::now() < end,
                "{what}: {:?}\n{:?}\n{}",
                self.e.status(),
                self.batches,
                calls(&self.t)
            );
        }
    }
    /// Long enough for a run that must not start to show itself.
    pub(super) fn stays(&mut self) {
        let end = std::time::Instant::now() + Duration::from_millis(500);
        while std::time::Instant::now() < end {
            self.step();
        }
    }
    /// The process and the file of each run that was held, in order.
    pub(super) fn opened(&self) -> Vec<(String, String)> {
        let calls = calls(&self.t);
        let open = calls.lines().filter_map(|l| l.split_once(" open "));
        open.map(|(pid, f)| (pid.into(), f.into())).collect()
    }
    /// The machine goes, and with it each connection.
    pub(super) fn lose(&mut self) -> usize {
        fs::write(self.t.0.join("fail-pass"), "").unwrap();
        let opened = self.opened();
        let peers: std::collections::BTreeSet<_> = opened.iter().map(|(p, _)| p).collect();
        for pid in peers {
            let mut kill = std::process::Command::new("/bin/kill");
            assert!(kill.args(["-9", pid]).status().unwrap().success());
        }
        opened.len()
    }
    pub(super) fn release(&self, path: &str) {
        fs::remove_file(self.t.0.join(format!("hold-run-{path}"))).unwrap();
    }
    /// The file of the last held run, which goes on now until its result.
    fn end_last(&mut self) -> String {
        let path = self.opened().last().unwrap().1.clone();
        self.release(&path);
        self.until("its result", |w| w.said(&path).contains(&PASS));
        path
    }
    pub(super) fn said(&self, path: &str) -> Vec<(Decision, Option<Outcome>)> {
        let files = self.batches.iter().flat_map(|b| &b.files);
        files
            .filter(|f| f.file.path == path && f.decision != Decision::Cancelled)
            .map(|f| (f.decision, f.states.first().map(|s| s.outcome)))
            .collect()
    }
    /// The status shows no run for it, and a restart would owe it.
    pub(super) fn waits(&self, path: &str) {
        let view = self.e.status_view();
        let row = view.file_details().find(|f| f.file.path == path).unwrap();
        assert!(row.tier.is_none(), "{path} is not running");
        let Handover { queued, .. } = self.e.handover();
        let owed = queued.iter().filter(|(f, _)| f.path == path).count();
        assert_eq!(owed, 1, "{path} is queued");
    }
    pub(super) fn end(mut self, slots: usize) {
        self.until("settled", |w| {
            let c = w.e.control();
            c.ready && !c.running && w.e.status().files.iter().all(|f| f.current)
        });
        assert_eq!(self.o.usage(), usage(0, 0), "each slot given back");
        assert_eq!(self.most, slots, "{}", calls(&self.t));
        self.e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn two_slots_come_back_one_at_a_time() {
    let mut w = Lost::new("return-two", &NODE[..2], 2);
    let there = w.lose();
    w.until("one here", |w| w.opened().len() > there);
    w.stays();
    assert_eq!(w.opened().len(), there + 1, "{}", calls(&w.t));
    assert_eq!(w.o.usage(), usage(1, 0));
    let running = w.opened().last().unwrap().1.clone();
    let other = *NODE[..2].iter().find(|f| **f != running).unwrap();
    w.waits(other);
    assert_eq!(w.end_last(), running);
    w.until("the other", |w| w.opened().len() == there + 2);
    assert_eq!(w.end_last(), other);
    for path in &NODE[..2] {
        assert_eq!(w.said(path), [PASS]);
    }
    w.end(1);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn four_runs_of_two_lanes_come_back_one_per_lane() {
    let files = [NODE[0], NODE[1], NODE[2], "v.spec.mjs"];
    let mut w = Lost::new("return-lanes", &files, 3);
    let there = w.lose();
    w.until("one of each", |w| w.opened().len() == there + 2);
    w.stays();
    assert_eq!(w.opened().len(), there + 2, "{}", calls(&w.t));
    assert_eq!(w.o.usage(), usage(2, 0));
    // Vitest's run stays open, and node:test's go on one after another.
    let here: Vec<_> = w.opened().split_off(there);
    assert!(here.iter().any(|(_, f)| f == "v.spec.mjs"), "{here:?}");
    for path in NODE {
        w.release(path);
    }
    w.until("node:test", |w| NODE.iter().all(|f| w.said(f) == [PASS]));
    assert!(w.said("v.spec.mjs").is_empty());
    w.release("v.spec.mjs");
    w.until("Vitest", |w| w.said("v.spec.mjs") == [PASS]);
    w.end(2);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_of_a_waiting_file_runs_at_once_and_replaces_it() {
    let mut w = Lost::new("return-edit", &NODE, 3);
    let there = w.lose();
    w.until("one here", |w| w.opened().len() > there);
    w.stays();
    let running = w.opened().last().unwrap().1.clone();
    let edited = *NODE.iter().find(|f| **f != running).unwrap();
    w.t.write(edited, "export default 2;");
    w.e.reconcile();
    w.until("the edit", |w| w.opened().len() == there + 2);
    assert_eq!(w.opened().last().unwrap().1, edited);
    assert_eq!(w.o.usage(), usage(1, 1), "beside the one slot");
    w.release(edited);
    w.until("its result", |w| !w.said(edited).is_empty());
    for path in NODE.iter().filter(|f| **f != edited) {
        assert!(w.said(path).is_empty());
        w.release(path);
    }
    w.until("the others", |w| NODE.iter().all(|f| !w.said(f).is_empty()));
    for path in NODE {
        assert_eq!(w.said(path), [PASS], "one result each");
    }
    w.end(1);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn the_machine_comes_back_while_two_wait() {
    let mut w = Lost::new("return-back", &NODE, 3);
    let there = w.lose();
    w.until("one here", |w| w.opened().len() > there);
    w.stays();
    assert_eq!(w.opened().len(), there + 1);
    fs::remove_file(w.t.0.join("fail-pass")).unwrap();
    w.e.remote().unwrap().reach_now();
    w.stays();
    for path in NODE {
        w.release(path);
    }
    w.until("all", |w| NODE.iter().all(|f| !w.said(f).is_empty()));
    w.stays();
    for path in NODE {
        assert_eq!(w.said(path), [PASS], "never twice");
    }
    w.end(1);
}

/// The connection stays, and the lane wants three files here instead.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_healthy_machine_that_refuses_three_does_not_get_them_again() {
    let refused = NODE.iter().map(|f| Value::from(*f)).collect::<Vec<_>>();
    let mut w = Lost::with("return-refused", &NODE, 3, refused.into());
    for path in NODE {
        w.release(path);
    }
    w.until("all", |w| NODE.iter().all(|f| !w.said(f).is_empty()));
    for path in NODE {
        assert_eq!(w.said(path), [PASS]);
    }
    assert_eq!(calls(&w.t).matches(" admit ").count(), 3, "sent once each");
    w.end(1);
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_stop_while_two_wait_leaves_them_queued() {
    let mut w = Lost::new("return-stop", &NODE, 3);
    let there = w.lose();
    w.until("one here", |w| w.opened().len() > there);
    w.stays();
    w.e.hold_until(Some(u64::MAX));
    w.e.cancel().unwrap();
    w.until("stopped", |w| w.e.active_tiers().count() == 0);
    w.stays();
    assert_eq!(w.opened().len(), there + 1);
    assert_eq!(w.o.usage(), usage(0, 0));
    for path in NODE {
        w.waits(path);
        assert!(w.said(path).is_empty());
        w.release(path);
    }
    w.e.hold_until(None);
    w.until("all", |w| NODE.iter().all(|f| w.said(f) == [PASS]));
    w.end(1);
}
