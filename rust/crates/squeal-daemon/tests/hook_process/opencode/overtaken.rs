use super::*;

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn message_before_wake_acceptance_leaves_the_report_owed() {
    overtake(false);
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn message_after_wake_vote_takes_the_local_copy_once() {
    overtake(true);
}

fn overtake(accepted: bool) {
    fixture::with_clone(|pair| {
        let d = empty_start(pair);
        let scenario = if accepted { "ack" } else { "answer" };
        let mut initial = None;
        host(
            pair,
            &d,
            scenario,
            &["active", "blocked", "heard"],
            |step| match step {
                "active" => {
                    initial = Some(paid(pair, "main", 0, 0));
                    pair.roots[0].edit("broken", "first");
                    pair.produced(&d, 0, 1, 1);
                }
                "blocked" if !accepted => {
                    let pin = paid(pair, "main", 0, 0);
                    assert!(&pin == initial.as_ref().unwrap());
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        let idle = pin
                            .turn(tx)?
                            .idle
                            .expect("must not take over idle before voting");
                        assert_eq!(idle.revision, Some(1));
                        assert_eq!(idle.files, ["app\0x.test.mjs"]);
                        let keys = idle.keys.unwrap();
                        assert_eq!(keys.len(), 1);
                        assert_eq!(keys[0].0, idle.files[0]);
                        assert!(keys[0].1.is_some());
                        Ok(())
                    })
                    .unwrap();
                }
                "blocked" | "heard" => {
                    let pin = paid(pair, "main", 1, 1);
                    assert!(&pin == initial.as_ref().unwrap());
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                        assert!(pin.turn(tx)?.idle.is_none());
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
