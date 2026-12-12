//! The same cases as test/scheduler/promoted-remote.test.ts (011-499).
use squeal_json::{Value, parse};
use squeal_scheduler::*;

fn count(value: &Value) -> usize {
    value.as_i64().expect("count").try_into().unwrap()
}

fn run(case: &Value) {
    let name = case["name"].as_str().unwrap();
    let slots = count(&case["localSlots"]);
    let busy = case["localBusy"].as_bool().unwrap();
    let remote = match case.get("remoteGrant").unwrap() {
        Value::Null => None,
        grant => Some(count(grant)),
    };
    let timeout = match case.get("timeoutMs").unwrap() {
        Value::Null => None,
        ms => Some(ms.as_i64().unwrap().try_into().unwrap()),
    };
    let duration = case["durationMs"].as_i64().unwrap().try_into().unwrap();
    let chunks = case["chunks"].as_array().unwrap();
    let estimates = case["estimatesMs"].as_array().unwrap();
    assert_eq!(chunks.len(), estimates.len(), "{name}");

    // catchUpSide's tier sizes, with one runner worker per granted slot.
    let mut scheduler = Scheduler::new(Policy::new(4, 200, timeout));
    let mut ids = Vec::new();
    for i in 0..count(&case["files"]) {
        let id = FileId {
            project: 0,
            path: i.try_into().unwrap(),
        };
        let mut work = Work::new(id, format!("p{i}"), 1, Lane(0));
        work.promoted_placement = Placement::Remote(remote);
        work.duration_ms = Some(duration);
        scheduler.enqueue(0, work, Origin::Backlog);
        ids.push(id);
    }
    scheduler.promote(0, &ids, 600_000);

    let mut done = 0;
    let mut now = 123;
    for (chunk, estimate) in chunks.iter().zip(estimates) {
        let mut asks = 0;
        let step = scheduler.step(now, |ask| {
            asks += 1;
            (!busy).then(|| Grant::local(slots.min(ask.want)))
        });
        assert_eq!(asks, 0, "{name}: local capacity queried");
        let Step::Start(tier) = step else {
            panic!("{name}: {step:?}")
        };
        assert_eq!(tier.kind, Kind::Batch, "{name}");
        assert_eq!(tier.allocation, Allocation::Remote(remote), "{name}");
        assert_eq!(tier.files, ids[done..done + count(chunk)], "{name}");
        assert_eq!(tier.started_at, now, "{name}");
        assert_eq!(tier.deadline, timeout.map(|ms| now + ms), "{name}");
        assert_eq!(
            tier.estimated_end,
            now as f64 + estimate.as_i64().unwrap() as f64,
            "{name}"
        );
        done += tier.files.len();
        assert_eq!(scheduler.queued().count(), ids.len() - done, "{name}");
        assert!(scheduler.finish(
            tier.id,
            End::Completed,
            tier.files.into_iter().map(|id| (id, Report::Accepted))
        ));
        now += duration;
    }
    assert_eq!(done, ids.len(), "{name}");
    assert!(
        ids.iter()
            .all(|&id| scheduler.state(id).unwrap().1 == Phase::Settled),
        "{name}"
    );
    assert_eq!(
        scheduler.step(now, |_| unreachable!()),
        Step::Idle(None),
        "{name}"
    );
    println!("{name}: checked {} chunks", chunks.len());
}

#[test]
fn promoted_remote_contract() {
    let cases = parse(include_str!(
        "../../../../test/contracts/promoted-tier/cases.json"
    ))
    .unwrap();
    let cases = cases.as_array().unwrap();
    assert!(cases.len() >= 5);
    for case in cases {
        run(case);
    }
}
