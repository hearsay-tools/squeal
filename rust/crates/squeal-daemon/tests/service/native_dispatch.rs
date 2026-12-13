use super::*;
use socket::native::Stamp;
use squeal_daemon::consumers::{self, Slot};

fn stamp(d: &Daemon, op: Operation, hook: Hook, launch: bool) -> Stamp {
    let Reply::Prelude {
        eligible,
        stamp: Some(stamp),
    } = send(d, settings(&d.root), op, hook).unwrap()
    else {
        panic!("expected a stamp")
    };
    assert_eq!(eligible, launch);
    stamp
}

#[test]
fn socket_preludes_select_the_current_owner_without_registering_an_engine() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    let d = Daemon::init(&root);
    let slow = || event("main", None, Event::StopSlow { guarded: false });
    let stop = || {
        event(
            "child",
            None,
            Event::SubagentStop {
                active: true,
                fork: false,
            },
        )
    };
    assert!(matches!(
        send(&d, settings(&root), Operation::Preflight, slow()),
        Ok(Reply::Prelude {
            eligible: true,
            stamp: None
        })
    ));
    assert_eq!(
        send(&d, settings(&root), Operation::Leave, stop()).err(),
        Some(Refusal::NotRegistered)
    );
    for live in [false, true] {
        if live {
            register(&d, &root);
        }
        let main = open(&d, &root, start("main", "resume"));
        let child = open(&d, &root, start("child", "startup"));
        let before = stamp(&d, Operation::Preflight, slow(), !live);
        assert!(before.generation == main);
        for (op, hook) in [
            (Operation::Preflight, slow()),
            (Operation::Leave, stop()),
            (Operation::RecordWait, slow()),
        ] {
            assert_eq!(
                send(&d, changed(&root), op, hook).err(),
                Some(Refusal::Conflict)
            );
        }
        let waited = stamp(&d, Operation::RecordWait, slow(), false);
        let left = stamp(&d, Operation::Leave, stop(), false);
        assert!(waited == before && left.generation == child && left.leave.is_some());
        writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
            for (agent, hook, expected) in [("main", slow(), waited), ("child", stop(), left)] {
                let c = key(&root, agent).resolve(tx)?.unwrap();
                assert_eq!(
                    c.read(tx, Slot::StopWait)?.waits(hook.harness),
                    agent == "main"
                );
                let mark = consumers::compare_prior(
                    tx,
                    c.key(),
                    Some(&c),
                    &hook,
                    &Prior::Expected(expected),
                )?;
                assert_eq!(mark.is_some(), agent == "child");
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(
            d.call("stats", &[])["roots"].as_array().unwrap().len(),
            usize::from(live)
        );
    }
    d.shutdown();
}
