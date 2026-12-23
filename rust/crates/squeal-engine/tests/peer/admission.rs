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
    let decision = turn.finish(engine.active_tiers());
    wake.unwrap();
    assert!(decision.unsatisfiable.is_none());
    assert!(
        engine.control().last_loss.is_none(),
        "{:?}",
        engine.status()
    );
    (asks, decision.retry_at)
}

fn split() -> Scratch {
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
    t
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn unrelated_growth_keeps_the_next_admission() {
    let t = split();
    let mut a = t.start("p", "app", Seed::default());
    let mut c = t.start("w", "waiting", Seed::default());
    until(|| ready(&mut a));
    until(|| ready(&mut c));
    let pool = Capacity::new(1.try_into().unwrap(), 2.try_into().unwrap());
    let mut first = pool.register().unwrap();
    let mut waiting = pool.register().unwrap();
    turn(&mut a, &mut first, 1);
    assert_eq!(a.active_tier().unwrap().allocation, Allocation::Local(1));
    // Both projects are node:test, so they are one lane and make one ask
    // (032-551). The point stays: the same ask comes again after the growth,
    // without a new discovery, and gets the slot.
    let denied = turn(&mut c, &mut waiting, 1);
    assert_eq!(denied, (vec![Lane(0)], Some(26)));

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

// Count steps that establish progress, not polls waiting on a host reply.
#[derive(Debug, PartialEq)]
enum Milestone {
    Left,
    Right,
    Discard,
    Submit,
    Ack,
    Ask(Lane),
    Grant(Lane),
}

fn cold(growth: bool) -> Vec<Milestone> {
    use Milestone::*;
    use squeal_json::{array, object};

    let t = split();
    let mut c = t.start("w", "cold", Seed::default());
    let mut trace = Vec::new();
    let mut paths = Vec::new();
    let mut inject = |c: &mut WorktreeEngine| {
        // Four distinct additions. A restarting scan can exhaust all four
        // after Left alone. A progressing scan still sees growth after Ask.
        if growth && paths.len() < 4 {
            paths.push(format!("input-{}.mjs", paths.len()));
            let report = object! {"environmentObserved" => array![object! {
                "project" => "app", "paths" => paths.clone()
            }]};
            c.merge_shared(Some(&report), &[]).unwrap();
        }
    };
    until(|| {
        let before = c.discovered_closures();
        c.step_with(
            1,
            1000,
            |ask| {
                trace.push(Ask(ask.lane));
                None
            },
            |_| {},
        )
        .unwrap();
        assert!(c.control().last_loss.is_none(), "{:?}", c.status());
        if let Some((token, write)) = c.pending() {
            if matches!(write, Write::Inventory(_)) {
                trace.push(Submit);
                assert!(!c.control().ready);
                c.ack(token).unwrap();
                trace.push(Ack);
                assert!(c.control().ready);
                inject(&mut c);
            } else {
                assert!(matches!(write, Write::Revision(_)));
                c.ack(token).unwrap();
            }
        } else {
            let after = c.discovered_closures();
            if after > before {
                // One file per host. Between Left and Right, the second
                // host's environments are not known from replies yet.
                trace.push(if after == 1 { Left } else { Right });
                inject(&mut c);
            } else if before > after {
                trace.push(Discard);
            }
        }
        matches!(trace.last(), Some(Ask(_)))
    });
    inject(&mut c);
    assert_eq!(paths.len(), if growth { 4 } else { 0 });
    c.step_with(
        26,
        1000,
        |ask| {
            trace.push(Ask(ask.lane));
            trace.push(Grant(ask.lane));
            Some(squeal_scheduler::Grant::local(ask.want))
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(c.active_tier().unwrap().lane, Lane(0));
    c.shutdown().unwrap();
    trace
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn unrelated_growth_spares_cold_discovery() {
    use Milestone::*;
    let baseline = cold(false);
    assert_eq!(
        baseline,
        [
            Left,
            Right,
            Submit,
            Ack,
            Ask(Lane(0)),
            Ask(Lane(0)),
            Grant(Lane(0))
        ],
        // The hosts are two, seen in Left and Right, and their lane is one
        // (032-551). Growth between those two must not discard the first.
        "one refused ask, then the granted one"
    );
    assert_eq!(cold(true), baseline);
}

#[test]
#[ignore = "requires SQUEAL_NODE and SQUEAL_PEER_NODE"]
fn cold_growth_fences_both_sides_of_the_partial_scan() {
    use squeal_json::{array, object};

    let t = split();
    let mut c = t.start("w", "mixed", Seed::default());
    for (project, path) in [("right", "p.mjs"), ("left", "w.mjs")] {
        until(|| {
            assert!(!ready(&mut c));
            c.discovered_closures() == 1
        });
        // Both a not-yet-polled host and an already-scanned host matter.
        // The second snapshot grows only in left, not in app.
        let mixed = object! {"environmentObserved" => array![
            object! {"project" => "app", "paths" => array!["other.mjs"]},
            object! {"project" => project, "paths" => array![path]}
        ]};
        assert!(c.merge_shared(Some(&mixed), &[]).unwrap());
        assert!(!c.merge_shared(Some(&mixed), &[]).unwrap());
        until(|| {
            assert!(!ready(&mut c));
            assert!(c.discovered_closures() <= 1);
            c.discovered_closures() == 0
        });
    }
    until(|| {
        step(&mut c);
        if let Some((token, write)) = c.pending() {
            if let Write::Inventory(index) = write {
                for (project, path) in [("right", "p.mjs"), ("left", "w.mjs")] {
                    let files = index.projects[project].walk_files(c.ledger()).unwrap();
                    assert!(files.contains(&path.to_owned()));
                    assert!(!files.contains(&"other.mjs".into()));
                }
            }
            c.ack(token).unwrap();
        }
        c.control().ready
    });
    c.shutdown().unwrap();
}
