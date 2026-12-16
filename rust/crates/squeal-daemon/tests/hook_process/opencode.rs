//! Synthetic SDK by default. SQUEAL_REAL_HOSTS adds installed OpenCode serve.
//! Both use the clone socket for all decisions, transfers and votes.
use super::{Live, Pair, Pin, Slot, StoreKind, empty_start, fixture, layout, remaining, writer};
use squeal_daemon::{consumers, context};
use squeal_engine::outcomes::Outcome;
use squeal_hooks::{Harness::OpenCode, header};
use squeal_json::{Value, object};
use std::{
    fs, thread,
    time::{Duration, Instant},
};

// Keep one callback instance while Rust changes the real producer and checks
// durable state. The private sibling home is outside either watched worktree.
fn host(pair: &Pair<'_>, d: &Live, scenario: &str, steps: &[&str], mut at: impl FnMut(&str)) {
    let home = layout::home(&pair.roots[1]);
    let input = object! {
        "gates"=>concat!(env!("CARGO_MANIFEST_DIR"), "/tests/hook_process/opencode/gates.mjs"),
        "binding"=>pair.shim_facts(d, 0, OpenCode, "chat", "main"),
        "cwd"=>pair.roots[1].name(), "home"=>home.to_str().unwrap(), "scenario"=>scenario,
        "primer"=>header::primer(OpenCode, &"squeal".into())
    };
    thread::scope(|scope| {
        let js = scope.spawn(|| pair.js(1, include_str!("opencode/host.mjs"), &input));
        let end = Instant::now() + Duration::from_secs(30);
        let mut completed = 0;
        for &step in steps {
            while !home.join(step).try_exists().unwrap() && !js.is_finished() {
                assert!(Instant::now() < end, "waiting for {step}");
                thread::sleep(Duration::from_millis(5));
            }
            if js.is_finished() {
                break;
            }
            at(step);
            completed += 1;
            fs::write(home.join(format!("{step}.done")), []).unwrap();
        }
        assert_eq!(js.join().unwrap(), Value::from("done"));
        assert_eq!(completed, steps.len());
    });
}

fn paid(pair: &Pair<'_>, agent: &str, revision: i64, failures: usize) -> Pin {
    view(pair, "chat", agent, revision, failures)
}

fn view(pair: &Pair<'_>, session: &str, agent: &str, revision: i64, failures: usize) -> Pin {
    let key = pair.key(0, session, agent);
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let pin = key.resolve(tx)?.expect("missing OpenCode consumer");
        assert_eq!(pin.harness(tx)?, OpenCode);
        assert!(context::owed(tx, &pin)?.is_none());
        assert_eq!(
            pin.read(tx, Slot::Revision)?.stored(),
            Some(&revision.into())
        );
        let view = pin.view(tx)?;
        let contact = consumers::candidates(tx, &key.identity().worktree_id)?
            .into_iter()
            .find(|c| c.pin == pin)
            .unwrap();
        assert_eq!(contact.process.unwrap().pid, std::process::id());
        assert!(contact.last_seen_at >= pin.registered_at());
        // A missing view is not a pass. Include passes represented only by
        // the birth mark. The expected view can lag the actual producer.
        let mut ids = tx.prepare("SELECT check_id FROM known_states WHERE worktree_id=?")?;
        let ids = ids.query_map([&key.identity().worktree_id], |r| r.get::<_, i64>(0))?;
        let mut counts = [0, 0];
        for id in ids {
            match view.told(id?).expect("missing told entry").outcome {
                Outcome::Pass => counts[0] += 1,
                Outcome::Fail => counts[1] += 1,
                _ => panic!("unexpected told outcome"),
            }
        }
        assert_eq!(counts, [2 - failures, failures]);
        assert_eq!(contact.last_delivered_at.is_some(), revision != 0);
        Ok(pin)
    })
    .unwrap()
}

fn policy(pair: &Pair<'_>, field: &str, value: Value) {
    let path = pair.roots[0].path.join("squeal.config.json");
    let Value::Object(mut config) =
        squeal_json::parse(&fs::read_to_string(&path).unwrap()).unwrap()
    else {
        panic!("expected fixture policy")
    };
    config.insert(field, value);
    fs::write(path, squeal_json::to_string(&Value::Object(config))).unwrap();
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn messages_follow_the_registered_root() {
    fixture::with_clone(|pair| {
        policy(pair, "testCommand", object! {"denyWhenCurrent"=>true});
        let d = empty_start(pair);
        let mut initial = None;
        host(
            pair,
            &d,
            "messages",
            &["registered", "failed", "recovered", "childIdle"],
            |step| match step {
                "registered" => {
                    let main = paid(pair, "main", 0, 0);
                    let child = paid(pair, "leaf", 0, 0);
                    assert!(main.generation() != child.generation());
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        assert_eq!(
                            main.read(tx, Slot::TestCommandDenied)?.stored(),
                            Some(&0.into())
                        );
                        assert!(child.read(tx, Slot::TestCommandDenied)?.stored().is_none());
                        Ok(())
                    })
                    .unwrap();
                    initial = Some((main, child));
                    pair.roots[0].edit("broken", "first");
                    pair.produced(&d, 0, 1, 1);
                }
                "failed" => {
                    assert!(initial.as_ref().unwrap().0 == paid(pair, "main", 1, 1));
                    assert!(initial.as_ref().unwrap().1 == paid(pair, "leaf", 1, 1));
                    pair.roots[0].edit("fixed", "second");
                    pair.produced(&d, 0, 2, 0);
                }
                "recovered" => {
                    assert!(initial.as_ref().unwrap().0 == paid(pair, "main", 2, 0));
                    assert!(initial.as_ref().unwrap().1 == paid(pair, "leaf", 2, 0));
                }
                "childIdle" => {
                    assert!(initial.as_ref().unwrap().0 == paid(pair, "main", 2, 0));
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        assert!(pair.key(0, "chat", "leaf").resolve(tx)?.is_none());
                        Ok(())
                    })
                    .unwrap();
                }
                _ => unreachable!(),
            },
        );
        remaining(pair, 0);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn late_vote_cannot_pay_or_dispose_a_replacement() {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let key = pair.key(0, "chat", "main");
        let mut old = None;
        let mut replacement = None;
        host(
            pair,
            &d,
            "replace",
            &["held", "replaced", "late", "renewed"],
            |step| match step {
                "held" => old = Some(super::debt(pair, &key, OpenCode, false, true)),
                "replaced" => {
                    let pin = super::debt(pair, &key, OpenCode, false, true);
                    assert!(pin.generation() != old.as_ref().unwrap().generation());
                    replacement = Some(pin);
                }
                "late" => {
                    let pin = super::debt(pair, &key, OpenCode, false, true);
                    assert!(&pin == replacement.as_ref().unwrap());
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        let contact = consumers::candidates(tx, &key.identity().worktree_id)?
                            .pop()
                            .unwrap();
                        assert!(contact.pin == pin);
                        assert_eq!(contact.last_seen_at, pin.registered_at());
                        assert_eq!(contact.last_delivered_at, None);
                        Ok(())
                    })
                    .unwrap();
                }
                "renewed" => {
                    let pin = paid(pair, "main", 0, 0);
                    assert!(pin.generation() != replacement.as_ref().unwrap().generation());
                    assert!(pin.generation() != old.as_ref().unwrap().generation());
                }
                _ => unreachable!(),
            },
        );
        remaining(pair, 0);
        pair.shutdown(d);
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn idle_wake_echo_and_cancellation() {
    if std::env::var_os("SQUEAL_REAL_HOSTS").is_some() {
        installed::run();
    }
    fixture::with_clone(|pair| {
        // Exercise the configured 2 s idle case, not a race against the
        // default 500 ms debug-build budget for both Stop and promptAsync.
        policy(pair, "stop", object! {"waitMs"=>1500});
        let d = empty_start(pair);
        let mut initial = None;
        host(
            pair,
            &d,
            "wake",
            &["active", "accepted", "parked", "resumed", "refused"],
            |step| match step {
                "active" => {
                    initial = Some(paid(pair, "main", 0, 0));
                    pair.roots[0].edit("broken", "first");
                    pair.produced(&d, 0, 1, 1);
                }
                "accepted" | "resumed" => {
                    let pin = paid(pair, "main", 1, 1);
                    assert!(&pin == initial.as_ref().unwrap());
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        assert!(pin.turn(tx)?.idle.is_none());
                        Ok(())
                    })
                    .unwrap();
                    if step == "resumed" {
                        pair.roots[0].edit("fixed", "second");
                        pair.produced(&d, 0, 2, 0);
                    }
                }
                "parked" => {
                    let pin = initial.as_ref().unwrap();
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        let idle = pin.turn(tx)?.idle.unwrap();
                        assert_eq!(idle.revision, Some(1));
                        assert!(idle.files.is_empty());
                        Ok(())
                    })
                    .unwrap();
                }
                "refused" => assert!(&paid(pair, "main", 2, 0) == initial.as_ref().unwrap()),
                _ => unreachable!(),
            },
        );
        remaining(pair, 0);
        pair.shutdown(d);
    });
}

#[path = "opencode/overtaken.rs"]
mod overtaken;

#[path = "opencode/installed.rs"]
mod installed;
