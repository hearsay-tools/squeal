use super::*;
use squeal_scheduler::{Kind, capacity::Capacity};

fn project(t: &Scratch, tier: &str, local: bool) {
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
                e.wake_remote(true).unwrap();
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
            turn.finish(e.active_tier());
            if e.control().ready && !local {
                fs::write(t.0.join("fail-pass"), "").unwrap();
            }
            let Some((token, write)) = e.pending() else {
                return false;
            };
            let done = if let Write::Results(b) = write {
                assert_eq!(b.files[0].remote, None, "{b:?}");
                assert_eq!(b.files[0].decision, Decision::Accepted, "{b:?}");
                assert_eq!(pool.usage().local, 1);
                true
            } else {
                false
            };
            e.ack(token).unwrap();
            done
        });
        assert_eq!(asked, local);
        assert!(t.0.join("local").exists());
        seat.turn(now).finish(e.active_tier());
        assert_eq!(pool.usage().local, 0);
        e.shutdown().unwrap();
    }
}
