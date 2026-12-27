use super::*;
use squeal_scheduler::{Kind, capacity::Capacity};

pub(super) fn project(t: &Scratch, tier: &str, local: bool) {
    let mut config = object! {"coverage"=>object!{"enabled"=>false},"baseline"=>object!{"onStart"=>"lookup-then-run-missing"}};
    let Value::Object(ref mut obj) = config else {
        unreachable!()
    };
    if tier == "slow" {
        obj.insert(
            "slow",
            object! {"include"=>array!["**/a.test.mjs"],"trigger"=>"continuous"},
        );
    } else {
        obj.insert(
            "checks",
            array![object! {"name"=>"suite","runner"=>"vitest","at"=>"edit"}],
        );
    }
    if local {
        obj.insert("remote", object! {"alwaysLocal"=>array!["**/a.test.mjs"]});
    }
    t.write("squeal.config.json", &to_string(&config));
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn group_only_walk() {
    walk("group")
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn slow_only_walk() {
    walk("slow")
}
fn walk(tier: &str) {
    for start in ["on-demand", "eager"] {
        for first in ["a", "c"] {
            let t = Scratch::new(tier);
            project(&t, tier, false);
            let e = setup(
                &t,
                object! {"stack"=>array![first,"b"],"whenFull"=>"wait","start"=>start},
                object! {"files"=>array!["a.test.mjs"],"tier"=>tier},
            );
            if start == "on-demand" {
                assert!(e.remote().unwrap().dormant());
                assert_eq!(slots(&t), 0);
                // 032-431: admission only; the walk settles off the owner.
                if let Err(why) = e.wake_remote(true) {
                    let why = why.to_string();
                    assert!(why.contains("once a lease is claimed"), "{why}");
                }
                assert_eq!(
                    e.remote().unwrap().settled_cut(),
                    Some(squeal_remote::pool_router::WalkCut::Bound)
                );
            } else {
                e.remote().unwrap().settled();
            }
            let summary = e.remote().unwrap().summary();
            if first == "a" {
                assert!(summary.contains("pool b:"), "{summary}");
            } else {
                assert!(
                    summary.contains("pool c:") && summary.contains("refused"),
                    "{summary}"
                );
                assert!(!t.0.join("calls").exists());
            }
            assert_eq!(slots(&t), 1);
            e.shutdown().unwrap();
            assert_eq!(slots(&t), 0);
        }
    }
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn automatic_group() {
    automatic("group", false)
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn automatic_slow() {
    automatic("slow", false)
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn forced_pass_error() {
    automatic("group", true)
}
fn automatic(tier: &str, error: bool) {
    let t = Scratch::new(tier);
    project(&t, tier, false);
    let mut e = setup(
        &t,
        lane("box", "not-run"),
        object! {"files"=>array!["a.test.mjs"],"error"=>error},
    );
    e.wake_remote(true).unwrap();
    let mut now = 0;
    until(|| {
        now += 20;
        e.step_with(
            now,
            1000 + now as i64,
            |ask| {
                assert_ne!(ask.kind, Kind::Slow, "{ask:?}");
                None
            },
            |_| {},
        )
        .unwrap();
        assert!(e.control().problem.is_none(), "{:?}", e.status());
        let Some((token, write)) = e.pending() else {
            return false;
        };
        let done = if let Write::Results(b) = write {
            if error {
                assert_eq!(b.end, End::Crashed, "{b:?}");
                assert!(
                    b.failure
                        .as_ref()
                        .unwrap()
                        .to_string()
                        .contains("forced pass error"),
                    "{b:?}"
                );
            } else {
                assert_eq!(b.files[0].remote.as_deref(), Some("box"), "{b:?}");
            }
            true
        } else {
            false
        };
        e.ack(token).unwrap();
        done
    });
    assert_closed(
        &t,
        if tier == "group" {
            "group:suite:vitest"
        } else {
            "slow:vitest"
        },
    );
    e.shutdown().unwrap();
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn local_and_fallback_own_capacity_through_ack() {
    for local in [true, false] {
        let t = Scratch::new("handoff");
        project(&t, "group", local);
        fs::write(t.0.join("local-peer"), "").unwrap();
        let pool = Capacity::new(1.try_into().unwrap(), 1.try_into().unwrap());
        let mut seat = pool.register().unwrap();
        let mut e = with_capacity(&t, lane("box", "local"), single(), Some(&seat));
        e.wake_remote(true).unwrap();
        let mut now = 0;
        let mut asked = false;
        until(|| {
            now += 20;
            let mut turn = seat.turn(now);
            e.step_with(
                now,
                1000 + now as i64,
                |ask| {
                    asked = true;
                    turn.offer(ask)
                },
                |_| {},
            )
            .unwrap();
            turn.finish(e.active_tiers());
            if e.control().ready && !local {
                fs::write(t.0.join("fail-pass"), "").unwrap();
            }
            let Some((token, write)) = e.pending() else {
                return false;
            };
            let done = if let Write::Results(b) = write {
                assert_eq!(b.files[0].remote, None, "{b:?}");
                if b.end == End::Cancelled {
                    // Sent away and back: queued, and nothing asked for yet.
                    assert!(!local && !asked && pool.usage().local == 0, "{b:?}");
                    e.ack(token).unwrap();
                    return false;
                }
                assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
                assert_eq!(pool.usage().local, 1);
                true
            } else {
                false
            };
            e.ack(token).unwrap();
            done
        });
        assert!(asked, "the planner's own offer, both ways");
        assert!(t.0.join("local").exists());
        seat.turn(now).finish(e.active_tiers());
        assert_eq!(pool.usage().local, 0);
        e.shutdown().unwrap();
    }
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn beside_success() {
    beside(End::Completed)
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn beside_error() {
    beside(End::Crashed)
}
#[test]
#[ignore = "requires SQUEAL_NODE"]
fn beside_cancel() {
    beside(End::Cancelled)
}

#[test]
#[ignore = "requires SQUEAL_NODE"]
fn beside_loss_during_close() {
    beside(End::Lost)
}

fn beside(expected: End) {
    use squeal_engine::assembly::CancelCause::Stop;
    let t = Scratch::new("beside");
    t.write(
        "squeal.config.json",
        r#"{"coverage":{"enabled":false},"baseline":{"onStart":"lookup-then-run-missing"}}"#,
    );
    t.write("b.test.mjs", "export default 1;");
    let Value::Object(mut entry) = lane("box", "not-run") else {
        unreachable!()
    };
    entry.insert("start", "on-demand");
    let mut e = setup(
        &t,
        entry.into(),
        object! {"files"=>array!["a.test.mjs","b.test.mjs"],"cancel"=>expected == End::Cancelled,"error"=>expected == End::Crashed,"stall"=>expected == End::Lost},
    );
    // Gate only peer replies, never supply a lane or a scheduler selection.
    let peer = include_str!("../peer.cjs")
        .replace("function run(a, reply, log, id)", "async function run(a, reply, log, id)")
        .replace("if (config.error)", r#"if (fs.existsSync('batch') && !opts.lane && files.every((f) => f.path === 'a.test.mjs')) {
            for(let n=0;n<3000 && !fs.existsSync('release');n++) await new Promise(r => setTimeout(r, 5));
        }
        if (!opts.lane?.startsWith('beside:')) config.cancel = config.error = config.stall = false;
        if (config.error)"#)
        .replace("log(\"close\");", r#"log("close"); if (config.stall) {
            const gate = setInterval(() => {
                if (fs.existsSync('release')) { clearInterval(gate); reply(null); }
            }, 5);
            return;
        }"#);
    fs::write(t.0.join("peer.cjs"), peer).unwrap();
    e.enable_kit();
    e.wake_remote(true).unwrap();
    let calls = || fs::read_to_string(t.0.join("calls")).unwrap_or_default();
    // Both files pass once. Then a named batch holds the session that lists.
    let settle = |e: &mut WorktreeEngine, done: &dyn Fn(&WorktreeEngine) -> bool| {
        until(|| {
            step(e, 0);
            if let Some((token, _)) = e.pending() {
                e.ack(token).unwrap();
            }
            done(e)
        })
    };
    settle(&mut e, &|e| {
        let files = e.status().files;
        files.len() == 2 && files.iter().all(|f| f.current)
    });
    e.hold_until(Some(1));
    let before = e.status().revision;
    fs::write(t.0.join("batch"), "").unwrap();
    t.write("a.test.mjs", "export default 2;");
    e.reconcile();
    settle(&mut e, &|e| {
        e.control().ready && e.status().revision > before
    });
    let a = squeal_store::repos::TestFileRef::new("", "a.test.mjs");
    e.request(&[a], 10_000).unwrap();
    e.hold_until(None);
    settle(&mut e, &|_| calls().matches(" run fast").count() == 2);
    let held = e.active_tier().unwrap().clone();
    assert_eq!(held.kind, Kind::Batch);
    t.write("b.test.mjs", "export default 2;");
    e.reconcile();
    until(|| {
        assert!(!step(&mut e, 1));
        calls().contains(" run beside:vitest")
    });
    let log = calls();
    let mut ids = log
        .lines()
        .filter_map(|line| line.strip_suffix(" start vitest"));
    // Another session costs a connection for every batch (032-1032). Only the
    // edit beside the batch has one of its own.
    let (fast, edit) = (ids.next().unwrap(), ids.next().unwrap());
    assert!(edit != fast && ids.next().is_none(), "{log}");
    assert_eq!(log.matches(&format!("{fast} run fast")).count(), 2);
    assert!(log.contains(&format!("{edit} run beside:vitest")));
    let mut now = 1;
    if expected == End::Lost {
        until(|| calls().contains(&format!("{edit} close")));
        assert!(e.cancel_with(Stop).unwrap());
        // The virtual clock starts at 1. Check both sides of the actual
        // cancellation deadline with a complete reply retained before close.
        now += 2_000;
        assert!(!step(&mut e, now - 1));
    } else if expected == End::Cancelled {
        assert!(e.cancel_with(Stop).unwrap());
        assert!(!e.cancel_with(Stop).unwrap());
    }
    e.hold_until(Some(10000)); // Do not immediately retry a cancelled edit.
    until(|| step(&mut e, now));
    let token = e.pending().unwrap().0;
    let raw = e.pending_kit_report().unwrap().clone();
    assert!(!e.status().files.iter().any(|f| f.current));
    assert!(e.ack(token + 1).is_err());
    assert_eq!(e.pending_tier_load(), Some(2.));
    assert_eq!(e.pending_run().unwrap().started_at, 1001);
    assert_eq!(e.pending_kit_report(), Some(&raw));
    e.ack(token).unwrap();
    let run = e.take_kit_run().unwrap();
    assert_eq!(run.raw.as_ref(), Some(&raw));
    assert_eq!(run.delivered, (expected == End::Cancelled).then_some(Stop));
    let batch = run.committed;
    assert_eq!(batch.end, expected, "{batch:?}");
    assert_eq!(batch.files[0].file.path, "b.test.mjs");
    assert_eq!(e.active_tier(), Some(&held));
    assert!(e.control().executing);
    let trace = calls();
    assert!(trace.contains(&format!("{edit} close")), "{trace}");
    assert!(!trace.contains(&format!("{fast} close")));
    assert!(!trace.contains(&format!("{fast} cancel")));
    assert_eq!(
        trace.contains(&format!("{edit} cancel")),
        expected == End::Cancelled
    );
    if expected == End::Crashed {
        let why = batch.failure.unwrap().to_string();
        assert!(
            why.contains("Vitest beside:vitest:") && why.contains("forced pass error"),
            "{why}"
        );
    }
    if expected == End::Completed {
        assert_eq!(batch.files[0].decision, Decision::Accepted);
        assert_eq!(batch.files[0].remote.as_deref(), Some("box"));
    }
    if expected == End::Cancelled {
        assert_eq!(batch.files[0].decision, Decision::Cancelled);
        assert_eq!(raw["end"], "completed");
    }
    if expected == End::Lost {
        assert_eq!(raw["end"], "completed");
        assert_eq!(raw["completedFiles"][0]["path"], "b.test.mjs");
    }
    assert_eq!(
        e.status().files.iter().any(|f| f.current),
        expected == End::Completed
    );
    fs::write(t.0.join("release"), "").unwrap();
    until(|| step(&mut e, now));
    let (second, Write::Results(slow_batch)) = e.pending().unwrap() else {
        panic!()
    };
    assert_ne!(second, token);
    assert_ne!(slow_batch.seq, batch.seq);
    assert_eq!(slow_batch.files[0].file.path, "a.test.mjs");
    assert_eq!(slow_batch.files[0].decision, Decision::Accepted);
    assert!(e.ack(token).is_err());
    assert_eq!(e.pending_tier_load(), Some(1.));
    assert_eq!(e.pending_run().unwrap().started_at, 1000);
    e.ack(second).unwrap();
    assert_eq!(e.take_kit_run().unwrap().delivered, None);
    t.write("b.test.mjs", "export default 3;");
    e.reconcile();
    e.hold_until(None);
    assert_eq!(result(&mut e, now).files[0].decision, Decision::Accepted);
    assert_eq!(calls().matches(&format!("{fast} run fast")).count(), 3);
    assert!(!calls().contains(&format!("{fast} close")));
    assert!(e.status().files.iter().all(|f| f.current));
    e.shutdown().unwrap();
}

fn step(e: &mut WorktreeEngine, now: u64) -> bool {
    e.step_with_load(
        now,
        1000 + now as i64,
        |ask| Some(squeal_scheduler::Grant::local(ask.want)),
        |_| {},
        || Some(1. + now as f64),
    )
    .unwrap();
    assert!(e.control().problem.is_none(), "{:?}", e.status());
    match e.pending() {
        Some((_, Write::Results(_))) => true,
        Some((token, _)) => {
            e.ack(token).unwrap();
            false
        }
        None => false,
    }
}
