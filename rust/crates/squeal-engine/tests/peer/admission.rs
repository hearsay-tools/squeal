use super::fixture::*;
use squeal_engine::assembly::{Seed, WorktreeEngine, Write};
use squeal_scheduler::{
    Allocation, Lane,
    capacity::{Admission, Capacity},
};
use std::fs;

fn turn(engine: &mut WorktreeEngine, owner: &mut Admission, now: u64) -> (Vec<Lane>, Option<u64>) {
    let mut asks = vec![];
    let mut turn = owner.turn(now);
    let wake = engine.step_with(
        now,
        1000,
        |ask| {
            asks.push(ask.lane);
            turn.offer(ask)
        },
        |_| {},
    );
    let decision = turn.finish(engine.active_tier());
    wake.unwrap();
    assert!(decision.unsatisfiable.is_none());
    assert!(
        engine.control().last_loss.is_none(),
        "{:?}",
        engine.status()
    );
    (asks, decision.retry_at)
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn unrelated_growth_keeps_the_next_admission() {
    let t = Scratch::new(false);
    for root in ["w", "p"] {
        for path in ["a.test.mjs", "b.test.mjs"] {
            fs::write(
                t.0.join(root).join(path),
                "import test from 'node:test'; test('ok', () => {});",
            )
            .unwrap();
        }
    }
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    fs::write(
        t.0.join("w/squeal.config.json"),
        format!(
            r#"{{
        "nodeTest":[{{"name":"left","node":"{node}","include":["a.test.mjs"]}},
                    {{"name":"right","node":"{node}","include":["b.test.mjs"]}}],
        "baseline":{{"onStart":"lookup-then-run-missing"}},
        "observe":{{"runtimeInputs":false}},"coverage":{{"enabled":false}}
    }}"#
        ),
    )
    .unwrap();
    let mut a = t.start("p", "app", Seed::default());
    let mut c = t.start("w", "waiting", Seed::default());
    until(|| ready(&mut a));
    until(|| ready(&mut c));
    let pool = Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let mut first = pool.register().unwrap();
    let mut waiting = pool.register().unwrap();
    turn(&mut a, &mut first, 1);
    assert_eq!(a.active_tier().unwrap().allocation, Allocation::Local(1));
    let denied = turn(&mut c, &mut waiting, 1);
    assert_eq!(denied, (vec![Lane(0), Lane(1)], Some(26)));

    // The writer committed A's first report but A still owns the slot until ack.
    until(|| {
        turn(&mut a, &mut first, 2);
        if let Some((token, write)) = a.pending() {
            if matches!(write, Write::Results(_)) {
                return true;
            }
            a.ack(token).unwrap();
            first.turn(2).finish(a.active_tier());
        }
        false
    });
    let report = a.learned().unwrap();
    assert_eq!(
        report["observed"][0]["testFile"]["project"].as_str(),
        Some("app")
    );
    let changed = c.merge_shared(Some(report), &[]).unwrap();
    assert_eq!(turn(&mut c, &mut waiting, 26), (denied.0, Some(51)));
    assert!(!changed);
    assert!(c.control().ready);

    a.ack(a.pending().unwrap().0).unwrap();
    first.turn(27).finish(a.active_tier());
    assert_eq!(turn(&mut a, &mut first, 28), (vec![Lane(0)], Some(53)));
    turn(&mut c, &mut waiting, 51);
    let tier = c.active_tier().unwrap();
    assert_eq!(tier.allocation, Allocation::Local(1));
    assert_eq!(tier.lane, Lane(0));
    a.shutdown().unwrap();
    c.shutdown().unwrap();
}
