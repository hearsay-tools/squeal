//! The SDK is synthetic. All decisions, transfers and votes use the clone socket.
use super::{Live, Pair, Pin, Slot, StoreKind, empty_start, fixture, layout, remaining, writer};
use squeal_daemon::{consumers, context};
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
    let key = pair.key(0, "chat", agent);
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
        assert_eq!(
            view.stored()
                .values()
                .filter(|v| v.outcome == squeal_engine::outcomes::Outcome::Fail)
                .count(),
            failures
        );
        if revision != 0 {
            assert!(contact.last_delivered_at.is_some());
        }
        Ok(pin)
    })
    .unwrap()
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn messages_follow_the_registered_root() {
    fixture::with_clone(|pair| {
        let policy = pair.roots[0].path.join("squeal.config.json");
        let config = fs::read_to_string(&policy).unwrap();
        fs::write(
            policy,
            config.replacen('{', r#"{"testCommand":{"denyWhenCurrent":true},"#, 1),
        )
        .unwrap();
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
