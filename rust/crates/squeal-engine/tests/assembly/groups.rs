use super::*;
use squeal_engine::assembly::CancelCause::Stop;
use squeal_scheduler::{Kind, Placement, capacity::Capacity};

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn pending_nudge_obeys_stop_moment_and_load_but_a_group_request_releases_it() {
    use squeal_scheduler::Allocation;
    let t = Scratch::new("required");
    t.write(
        "squeal.config.json",
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},
        "checks":[{"name":"suite","runner":"nodeTest","at":"stop",
        "limits":{"deferUnderLoad":{"maxDeferMs":20,"maxLoadPerCpu":2}}}]
    }"#,
    );
    let mut reg = t.reg();
    reg.promoted = Placement::Remote(Some(1)); // File promotion would not run here.
    let mut e = WorktreeEngine::start(reg, Seed::default(), 0).unwrap();
    let groups = ["suite".into()];
    assert!(e.request_groups(&groups).is_err());
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    e.nudge_pending();
    pump(&mut e, 0);
    assert_eq!(e.status().files[0].phase, Some(Phase::Queued));
    e.set_load_per_cpu(3.).unwrap();
    e.set_paused(Some(true));
    e.nudge_pending();
    assert_eq!(e.step(0, 1000).unwrap(), 20);
    assert!(e.quiet().unwrap());
    e.nudge_pending();
    assert_eq!(e.step(1, 1001).unwrap(), 20);
    assert!(e.control().quiet);
    assert_eq!(e.request_groups(&groups).unwrap(), 1);
    until(|| {
        pump(&mut e, 1);
        e.control().executing
    });
    let tier = e.active_tier().unwrap();
    assert_eq!(tier.kind, Kind::Slow);
    assert_eq!(tier.allocation, Allocation::Unleased);
    assert_eq!(result(&mut e, 1).files[0].decision, Decision::Accepted);
    assert_eq!(e.request_groups(&groups).unwrap(), 0);
    e.shutdown().unwrap();
}

/// 032-903: closed runners open again for a pause, and stay open until the
/// question that the opening asks once more has its answer.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn a_quiet_engine_asks_of_the_pause_and_does_not_close_before_the_answer() {
    let t = Scratch::new("asks");
    t.write(
        "squeal.config.json",
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false},
        "checks":[{"name":"suite","runner":"nodeTest","at":"pause"}]
    }"#,
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.asks_paused()
    });
    assert!(!e.quiet().unwrap());
    e.set_paused(Some(false));
    until(|| {
        pump(&mut e, 0);
        e.quiet().unwrap()
    });
    assert!(!e.asks_paused());
    e.set_paused(None);
    until(|| {
        pump(&mut e, 0);
        if e.control().ready {
            assert!(e.control().quiet || !e.quiet().unwrap());
        }
        if e.asks_paused() {
            e.set_paused(Some(true));
        }
        e.control().executing
    });
    assert_eq!(e.active_tier().unwrap().kind, Kind::Slow);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn tier_sample_is_from_launch_not_scheduling_or_completion() {
    let t = Scratch::new("tier-load");
    t.write("n.mjs", "export default 2;");
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.set_load_per_cpu(9.).unwrap();
    let mut samples = 0;
    until(|| {
        let launched = samples != 0;
        e.step_with_load(
            0,
            if launched { 2000 } else { 1000 },
            |ask| Some(squeal_scheduler::Grant::local(ask.want)),
            |_| {},
            || {
                samples += 1;
                Some(if launched { 5. } else { 1.25 })
            },
        )
        .unwrap();
        if let Some((token, write)) = e.pending() {
            if let Write::Results(r) = write {
                assert_eq!(r.at, 2000);
                assert_eq!(e.pending_run().unwrap().started_at, 1000);
                assert_eq!(e.pending_tier_load(), Some(1.25));
                assert_eq!(samples, 1);
                e.ack(token).unwrap();
                return true;
            }
            e.ack(token).unwrap();
        }
        assert_eq!(samples != 0, e.active_tier().is_some());
        false
    });
    assert_eq!(e.pending_tier_load(), None);
    e.shutdown().unwrap();
}

fn gated_passes(
    t: &Scratch,
) -> (
    WorktreeEngine,
    Capacity,
    impl FnMut(&mut WorktreeEngine) -> bool,
) {
    t.write(".gitignore", "node_modules/\n");
    fs::create_dir(t.0.join("repo/node_modules")).unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        t.0.join("repo/node_modules/vitest"),
    )
    .unwrap();
    t.write("package.json", r#"{"type":"module"}"#);
    t.write(
        "vitest.config.mjs",
        "export default {test:{cache:false,include:['a.test.mjs','b.test.mjs']}};",
    );
    t.write("squeal.config.json",r#"{"slow":{"include":["**/a.test.mjs"],"trigger":"continuous","maxWorkers":1},"baseline":{"onStart":"lookup-then-run-missing"},"coverage":{"enabled":false}}"#);
    let test = |name| {
        format!(
            r#"import {{it}} from 'vitest';
import {{writeFileSync,existsSync}} from 'node:fs';
it('holds', {{timeout:30000}}, async () => {{
    writeFileSync('../{name}', 'started');
    while(!existsSync('../release')) await new Promise(done => setTimeout(done, 10));
}});"#
        )
    };
    t.write("a.test.mjs", &test("slow"));
    t.write(
        "b.test.mjs",
        "import {it} from 'vitest'; it('baseline', () => {});",
    );
    let pool = Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap());
    let mut seat = pool.register().unwrap();
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    e.remote_capacity(seat.handoff());
    e.enable_kit();
    let mut step = move |e: &mut WorktreeEngine| {
        let mut turn = seat.turn(0);
        e.step_with(0, 1000, |ask| turn.offer(ask), |_| {}).unwrap();
        turn.finish(e.active_tiers());
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        match e.pending() {
            Some((_, Write::Results(_))) => true,
            Some((token, _)) => {
                e.ack(token).unwrap();
                false
            }
            None => false,
        }
    };
    until(|| step(&mut e));
    e.ack(e.pending().unwrap().0).unwrap();
    until(|| {
        assert!(!step(&mut e));
        t.0.join("slow").exists()
    });
    assert_eq!(e.active_tier().unwrap().kind, Kind::Slow);
    t.write("b.test.mjs", &test("edit"));
    e.reconcile();
    until(|| {
        assert!(!step(&mut e));
        t.0.join("edit").exists()
    });
    assert_eq!(pool.usage().local, 1);
    assert_eq!(pool.usage().unleased, 1);
    (e, pool, step)
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn slow_stop_while_the_edit_is_running_preserves_both_writes() {
    let t = Scratch::new("slow-first");
    let (mut e, pool, mut step) = gated_passes(&t);
    let slow = e.active_tier().unwrap().id;
    assert!(e.cancel_tier(slow, Stop).unwrap());
    until(|| step(&mut e));
    let (token, Write::Results(batch)) = e.pending().unwrap() else {
        panic!()
    };
    assert_eq!(batch.end, End::Cancelled, "{batch:?}");
    assert_eq!(batch.files[0].file.path, "a.test.mjs");
    let raw = e.pending_kit_report().unwrap().clone();
    fs::write(t.0.join("release"), "").unwrap();
    until(|| {
        assert!(step(&mut e));
        !e.control().executing
    });
    assert_eq!(e.pending_kit_report(), Some(&raw));
    assert!(e.ack(token + 1).is_err());
    assert_eq!(pool.usage().local, 1);
    e.ack(token).unwrap();
    assert_eq!(e.take_kit_run().unwrap().delivered, Some(Stop));
    assert_eq!(e.active_tier().unwrap().kind, Kind::Edit);
    until(|| step(&mut e));
    assert_eq!(pool.usage().local, 0);
    assert_eq!(pool.usage().unleased, 1);
    assert!(e.ack(token).is_err());
    e.ack(e.pending().unwrap().0).unwrap();
    let edit = e.take_kit_run().unwrap();
    assert_eq!(edit.delivered, None);
    assert_eq!(edit.committed.files[0].file.path, "b.test.mjs");
    assert_eq!(edit.committed.files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn hold_stops_both_gated_passes() {
    check_hold(false);
}

#[test]
#[ignore = "requires SQUEAL_NODE and pnpm install"]
fn hold_stops_the_batch_while_the_edit_awaits_ack() {
    check_hold(true);
}

fn check_hold(edit_pending: bool) {
    let t = Scratch::new("hold");
    let (mut e, _pool, mut step) = gated_passes(&t);
    let slow = e.active_tier().unwrap().id;
    if edit_pending {
        assert!(e.cancel_with(Stop).unwrap());
        until(|| step(&mut e));
        let (_, Write::Results(edit)) = e.pending().unwrap() else {
            panic!()
        };
        assert_eq!(edit.files[0].file.path, "b.test.mjs");
        assert!(e.control().executing);
    }
    e.hold_until(Some(100_000));
    e.cancel().unwrap();
    assert!(!e.cancel_tier(slow, Stop).unwrap(), "hold missed the batch");
    let mut files = Vec::new();
    for _ in 0..2 {
        until(|| step(&mut e));
        let (token, Write::Results(batch)) = e.pending().unwrap() else {
            panic!()
        };
        assert_eq!(batch.end, End::Cancelled, "{batch:?}");
        assert!(e.ack(token + 1).is_err());
        e.ack(token).unwrap();
        let run = e.take_kit_run().unwrap();
        assert_eq!(run.delivered, Some(Stop));
        files.push(run.committed.files[0].file.path.clone());
    }
    files.sort();
    assert_eq!(files, ["a.test.mjs", "b.test.mjs"]);
    assert!(!e.control().executing);
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn lint_groups_keep_their_indices_but_never_run_as_tests() {
    let t = Scratch::new("lint-groups");
    t.write(
        "squeal.config.json",
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "lint":{"enabled":true},"coverage":{"enabled":false},
        "checks":[{"name":"style","lint":true,"at":"edit"},
                  {"name":"suite","runner":"nodeTest","at":"manual"}]
    }"#,
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    assert!(e.active_tier().is_none());
    assert_eq!(e.request_groups(&["suite".into()]).unwrap(), 1);
    assert_eq!(result(&mut e, 1).files[0].decision, Decision::Accepted);
    e.shutdown().unwrap();
}

#[path = "groups/batch.rs"]
mod batch;
#[path = "groups/moved.rs"]
mod moved;

// 032-350: a named request that meets an unacknowledged result publication
// is refused before admission with WouldBlock, so the client can replay it.
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn named_request_during_publication_is_busy_before_admission() {
    let t = Scratch::new("busy-request");
    t.write(
        "squeal.config.json",
        r#"{"nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],"baseline":{"onStart":"lookup-only"},"coverage":{"enabled":false}}"#,
    );
    t.write(
        "b.test.mjs",
        "import test from 'node:test';test('works',()=>{})",
    );
    let mut e = WorktreeEngine::start(t.reg(), Seed::default(), 0).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    let file = |e: &WorktreeEngine, path: &str| {
        let status = e.status();
        let row = status.files.iter().find(|f| f.file.path == path).unwrap();
        (row.file.clone(), row.phase)
    };
    let (a, _) = file(&e, "a.test.mjs");
    let (b, idle) = file(&e, "b.test.mjs");
    e.request(&[a], 10_000).unwrap();
    let mut token = None;
    until(|| {
        e.step(0, 1_000).unwrap();
        match e.pending() {
            Some((held, Write::Results(_))) => token = Some(held),
            Some((other, _)) => e.ack(other).unwrap(),
            None => (),
        }
        token.is_some()
    });
    assert!(!e.control().ready);
    let refused = e.request(std::slice::from_ref(&b), 10_000).unwrap_err();
    assert_eq!(refused.kind(), std::io::ErrorKind::WouldBlock, "{refused}");
    assert_eq!(file(&e, "b.test.mjs").1, idle, "admitted before refusing");
    e.ack(token.unwrap()).unwrap();
    until(|| {
        pump(&mut e, 0);
        e.control().ready
    });
    let mut unlisted = b.clone();
    unlisted.path = "missing.test.mjs".into();
    let refused = e.request(&[unlisted], 10_000).unwrap_err();
    assert_ne!(refused.kind(), std::io::ErrorKind::WouldBlock, "{refused}");
    e.request(&[b], 10_000).unwrap();
    assert_eq!(file(&e, "b.test.mjs").1, Some(Phase::Queued));
    e.shutdown().unwrap();
}
