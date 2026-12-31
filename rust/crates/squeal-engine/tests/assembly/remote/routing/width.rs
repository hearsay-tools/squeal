//! 032-371: routed width from the local table (research 367 F1, s1 to s6).
//! The fake peer answers both sides and traces each call as `here` (the
//! local launch) or `there`. Its table is ceiling 2 and floor 2 for the
//! project unless a test says otherwise. Vitest, since node:test backlog
//! runs in one-file slots.
use super::*;
use squeal_scheduler::Ask;
use squeal_scheduler::capacity::{Admission, Capacity, Usage};
use std::time::Instant;

const FILES: [&str; 4] = ["a.test.mjs", "b.test.mjs", "c.test.mjs", "d.test.mjs"];

fn table(project: &str, ceiling: i64, floor: i64) -> Value {
    object! {"projects"=>array![object!{"project"=>project,"ceiling"=>ceiling,"floor"=>floor,"group"=>0}]}
}
/// The fake peer names a Vitest project after nothing: `""`.
const APP: &str = "";
fn peer(t: &Scratch, files: usize, widths: Value) -> Value {
    vitest(t, "");
    for f in &FILES[1..files] {
        t.write(f, "export default 1;");
    }
    object! {"files"=>FILES[..files].to_vec(), "widths"=>widths, "trace"=>true}
}
fn vitest(t: &Scratch, extra: &str) {
    t.write(
        "squeal.config.json",
        &format!(r#"{{"coverage":{{"enabled":false}},"baseline":{{"onStart":"lookup-then-run-missing"}}{extra}}}"#),
    );
}
/// `planning` local opens the local host for listing first, as by default.
fn entry(planning: &str, loss: &str) -> Value {
    let Value::Object(mut v) = lane("box", loss) else {
        unreachable!()
    };
    v.insert("planning", planning);
    v.into()
}
fn calls(t: &Scratch) -> String {
    fs::read_to_string(t.0.join("calls")).unwrap_or_default()
}
fn local_starts(t: &Scratch) -> usize {
    fs::read_to_string(t.0.join("local"))
        .unwrap_or_default()
        .lines()
        .count()
}
/// Results until every file has one, as one or more tiers.
fn all(t: &Scratch, e: &mut WorktreeEngine, files: usize) -> Vec<ResultBatch> {
    let mut seen = std::collections::BTreeSet::new();
    let mut batches = vec![];
    within(t, || {
        assert!(e.status().problem.is_none(), "{:?}", e.status());
        if let Some(b) = pump(e, 0) {
            for f in &b.files {
                assert_eq!(f.decision, Decision::Accepted, "{b:?}");
                seen.insert(f.file.path.clone());
            }
            batches.push(b);
        }
        seen.len() >= files
    });
    batches
}
fn admits(t: &Scratch) -> Vec<String> {
    calls(t)
        .lines()
        .filter_map(|l| l.split_once(" admit ").map(|(_, a)| a.to_owned()))
        .collect()
}
fn runs(t: &Scratch) -> Vec<String> {
    calls(t)
        .lines()
        .filter_map(|l| l.split_once(" run ").map(|(_, r)| r.to_owned()))
        .collect()
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn s1_cold_remote_plan_keeps_defaults_and_never_reads_the_destination_table() {
    let t = Scratch::new("width-cold");
    let mut e = setup(
        &t,
        entry("remote", "not-run"),
        peer(&t, 4, table(APP, 2, 2)),
    );
    e.wake_remote(true).unwrap();
    all(&t, &mut e, 4);
    let calls = calls(&t);
    assert!(calls.contains(" there start"), "{calls}");
    assert_eq!(
        local_starts(&t),
        0,
        "cold remote planning stays lazy: {calls}"
    );
    assert_eq!(admits(&t), ["background want=4 least=1"], "{calls}");
    assert_eq!(runs(&t), ["fast workers=4"], "{calls}");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn s2_local_plan_asks_the_destination_at_the_table_width() {
    let t = Scratch::new("width-local");
    fs::write(t.0.join("local-peer"), "").unwrap();
    let mut e = setup(&t, entry("local", "not-run"), peer(&t, 4, table(APP, 2, 2)));
    e.wake_remote(true).unwrap();
    all(&t, &mut e, 4);
    let calls = calls(&t);
    let here = calls.find(" here start").expect(&calls);
    assert!(
        here < calls.find(" admit ").unwrap(),
        "table before the ask: {calls}"
    );
    assert_eq!(admits(&t), ["background want=2 least=2"], "{calls}");
    assert_eq!(runs(&t), ["fast workers=2"], "{calls}");
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn s6_one_file_asks_one_worker() {
    let t = Scratch::new("width-one");
    fs::write(t.0.join("local-peer"), "").unwrap();
    let mut e = setup(&t, entry("local", "not-run"), peer(&t, 1, table(APP, 2, 2)));
    e.wake_remote(true).unwrap();
    all(&t, &mut e, 1);
    assert_eq!(admits(&t), ["background want=1 least=1"], "{}", calls(&t));
    assert_eq!(runs(&t), ["fast workers=1"], "{}", calls(&t));
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn another_project_and_no_table_keep_the_defaults() {
    for (name, widths) in [("other", table("other", 1, 1)), ("none", Value::Null)] {
        let t = Scratch::new(name);
        fs::write(t.0.join("local-peer"), "").unwrap();
        let mut e = setup(&t, entry("local", "not-run"), peer(&t, 4, widths));
        e.wake_remote(true).unwrap();
        all(&t, &mut e, 4);
        assert!(calls(&t).contains(" here start"), "{}", calls(&t));
        assert_eq!(
            admits(&t),
            ["background want=4 least=1"],
            "{name}: {}",
            calls(&t)
        );
        assert_eq!(runs(&t), ["fast workers=4"], "{name}: {}", calls(&t));
        e.shutdown().unwrap();
    }
}

/// A later local `values` event moves the next ask; a null table resets it.
/// Editing every file makes one checkpoint tier; the event rides the first
/// local planning call after the edit, before the destination ask.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn values_update_and_reset_the_next_ask() {
    let t = Scratch::new("width-values");
    fs::write(t.0.join("local-peer"), "").unwrap();
    let mut e = setup(&t, entry("local", "not-run"), peer(&t, 4, table(APP, 2, 2)));
    e.wake_remote(true).unwrap();
    all(&t, &mut e, 4);
    for (round, (next, ask)) in [
        (table(APP, 3, 3), "checkpoint want=3 least=3"),
        (Value::Null, "checkpoint want=4 least=1"),
    ]
    .into_iter()
    .enumerate()
    {
        fs::write(t.0.join("widths-next"), squeal_json::to_string(&next)).unwrap();
        let before = admits(&t).len();
        for f in FILES {
            t.write(f, &format!("export default {round};"));
        }
        e.reconcile();
        all(&t, &mut e, 4);
        assert!(!t.0.join("widths-next").exists(), "{}", calls(&t));
        assert_eq!(admits(&t)[before..], [ask], "{}", calls(&t));
    }
    e.shutdown().unwrap();
}

/// `until`, with the peer's calls when it times out.
fn within(t: &Scratch, mut ready: impl FnMut() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(start.elapsed() < Duration::from_secs(12), "{}", calls(t));
        std::thread::sleep(Duration::from_millis(4));
    }
}

/// One registration of a clone pool, driven as the daemon drives its owner.
struct Owner {
    pool: Capacity,
    seat: Admission,
    origin: Instant,
    asks: Vec<Ask>,
    at_result: Option<Usage>,
}
impl Owner {
    fn new(limit: usize) -> Self {
        let pool = Capacity::new(limit.try_into().unwrap(), 1.try_into().unwrap());
        let seat = pool.register().unwrap();
        Self {
            pool,
            seat,
            origin: Instant::now(),
            asks: vec![],
            at_result: None,
        }
    }
    /// The run comes back: its files are queued and nothing is charged.
    fn returned(&mut self, e: &mut WorktreeEngine) {
        let b = self.result(e);
        assert_eq!(b.end, End::Cancelled, "{b:?}");
        assert_eq!(self.at_result, Some(local(0)));
        assert!(self.asks.is_empty(), "{:?}", self.asks);
    }
    fn result(&mut self, e: &mut WorktreeEngine) -> ResultBatch {
        let mut batch = None;
        until(|| {
            std::thread::sleep(Duration::from_millis(4));
            let now = self.origin.elapsed().as_millis() as u64;
            let asks = &mut self.asks;
            let mut turn = self.seat.turn(now);
            let stepped = e.step_with(
                now,
                1000 + now as i64,
                |ask| {
                    asks.push(ask);
                    turn.offer(ask)
                },
                |_| {},
            );
            turn.finish(e.active_tiers());
            stepped.unwrap();
            if let Some((token, write)) = e.pending() {
                if let Write::Results(b) = write {
                    batch = Some(b.clone());
                    self.at_result = Some(self.pool.usage());
                }
                e.ack(token).unwrap();
                self.seat.turn(now).interrupted(e.active_tiers());
            }
            batch.is_some()
        });
        batch.unwrap()
    }
}
fn local(n: usize) -> Usage {
    Usage {
        local: n,
        reserved: 0,
        unleased: 0,
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn s3_local_plan_fallback_leases_the_table_width() {
    let t = Scratch::new("width-fallback");
    fs::write(t.0.join("local-peer"), "").unwrap();
    fs::write(t.0.join("lose-admit"), "").unwrap();
    let mut o = Owner::new(4);
    let peer = peer(&t, 4, table(APP, 2, 2));
    let mut e = with_capacity(&t, entry("local", "local"), peer, Some(&o.seat));
    e.wake_remote(true).unwrap();
    o.returned(&mut e);
    let b = o.result(&mut e);
    assert_eq!(b.files.len(), 4, "{b:?}");
    assert!(b.files.iter().all(|f| f.remote.is_none()), "{b:?}");
    assert_eq!(admits(&t), ["background want=2 least=2"], "{}", calls(&t));
    assert_eq!(o.at_result, Some(local(2)), "leased at the table width");
    assert_eq!(runs(&t), ["fast workers=2"], "{}", calls(&t));
    e.shutdown().unwrap();
}

/// 367 F3, TS parity: the first cold fallback is planned here before any
/// local start, so its lease has the defaults. The table arrives with
/// that local start and serves later plans. Pinned so a change is seen.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn first_cold_fallback_leases_before_the_table() {
    let t = Scratch::new("width-cold-fallback");
    fs::write(t.0.join("local-peer"), "").unwrap();
    fs::write(t.0.join("lose-admit"), "").unwrap();
    let mut o = Owner::new(4);
    let peer = peer(&t, 4, table(APP, 2, 2));
    let mut e = with_capacity(&t, entry("remote", "local"), peer, Some(&o.seat));
    e.wake_remote(true).unwrap();
    o.returned(&mut e);
    let b = o.result(&mut e);
    assert_eq!(b.files.len(), 4, "{b:?}");
    assert_eq!(admits(&t), ["background want=4 least=1"], "{}", calls(&t));
    assert_eq!(o.at_result, Some(local(4)), "defaults: no table yet");
    assert_eq!(runs(&t), ["fast workers=4"], "{}", calls(&t));
    assert_eq!(local_starts(&t), 1);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn s5_always_local_asks_the_clone_pool_at_the_table_width() {
    let t = Scratch::new("width-direct");
    fs::write(t.0.join("local-peer"), "").unwrap();
    let mut o = Owner::new(4);
    let peer = peer(&t, 4, table(APP, 2, 2));
    vitest(&t, r#","remote":{"alwaysLocal":["**/*.test.mjs"]}"#);
    let mut e = with_capacity(&t, entry("local", "not-run"), peer, Some(&o.seat));
    e.wake_remote(true).unwrap();
    let b = o.result(&mut e);
    assert_eq!(b.files.len(), 4, "{b:?}");
    assert!(admits(&t).is_empty(), "{}", calls(&t));
    let asked: Vec<_> = o.asks.iter().map(|a| (a.want, a.least)).collect();
    assert!(asked.iter().all(|w| *w == (2, 2)), "{:?}", o.asks);
    assert_eq!(runs(&t), ["fast workers=2"], "{}", calls(&t));
    e.shutdown().unwrap();
}

/// 367 s4 under decision 19219 (026-33's permanent clamp, as stable): the
/// destination's permanent maximum is 1 below a known 2/2 ask. The ask
/// stays 2/2, so temporary contention there waits; a positive grant of 1
/// is accepted and the whole multi-file batch runs at 1, not split or
/// cancelled.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn s4_a_destination_clamp_below_least_runs_the_batch_at_its_grant() {
    let t = Scratch::new("width-clamp");
    fs::write(t.0.join("local-peer"), "").unwrap();
    let Value::Object(mut peer) = peer(&t, 4, table(APP, 2, 2)) else {
        unreachable!()
    };
    peer.insert("most", 1);
    let mut e = setup(&t, entry("local", "not-run"), peer.into());
    e.wake_remote(true).unwrap();
    let batches = all(&t, &mut e, 4);
    assert_eq!(batches.len(), 1, "{batches:?}");
    assert!(
        batches[0]
            .files
            .iter()
            .all(|f| f.remote.as_deref() == Some("box"))
    );
    assert_eq!(admits(&t), ["background want=2 least=2"], "{}", calls(&t));
    assert_eq!(runs(&t), ["fast workers=1"], "{}", calls(&t));
    assert!(!calls(&t).contains("cancel"), "{}", calls(&t));
    e.shutdown().unwrap();
}

/// 032-1310: an edit's run that comes back from its machine has no grant here
/// either. On the machine it has the grant of that machine.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn an_edit_that_comes_back_leaves_the_number_to_its_runner() {
    let t = Scratch::new("width-edit");
    fs::write(t.0.join("local-peer"), "").unwrap();
    let mut e = setup(&t, entry("local", "local"), peer(&t, 4, table(APP, 4, 1)));
    e.wake_remote(true).unwrap();
    all(&t, &mut e, 4);
    let first = runs(&t);
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    all(&t, &mut e, 1);
    assert_eq!(runs(&t)[first.len()..], ["fast workers=1"], "{}", calls(&t));
    fs::write(t.0.join("lose-admit"), "").unwrap();
    t.write("a.test.mjs", "export default 3;");
    e.reconcile();
    all(&t, &mut e, 1);
    assert_eq!(
        runs(&t)[first.len() + 1..],
        ["fast workers=-"],
        "{}",
        calls(&t)
    );
    e.shutdown().unwrap();
}
