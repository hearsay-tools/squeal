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
        send(
            &d,
            settings(&root),
            Operation::Leave {
                engine: None,
                expected: Stamp {
                    generation: Generation(format!("g{}", "0".repeat(32))),
                    turn: 0,
                    leave: None
                }
            },
            stop()
        )
        .err(),
        Some(Refusal::NotRegistered)
    );
    for live in [false, true] {
        let engine = live.then(|| register(&d, &root));
        let main = open(&d, &root, start("main", "resume"));
        let child = open(&d, &root, start("child", "startup"));
        let check = Operation::preflight(engine.clone());
        let before = stamp(&d, check.clone(), slow(), !live);
        let leave = Operation::Leave {
            engine: engine.clone(),
            expected: stamp(&d, check.clone(), stop(), !live),
        };
        let record = Operation::RecordWait {
            engine,
            expected: before.clone(),
        };
        assert!(before.generation == main);
        for (op, hook) in [
            (check, slow()),
            (leave.clone(), stop()),
            (record.clone(), slow()),
        ] {
            assert_eq!(
                send(&d, changed(&root), op, hook).err(),
                Some(Refusal::Conflict)
            );
        }
        let waited = stamp(&d, record, slow(), false);
        let left = stamp(&d, leave, stop(), false);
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

#[test]
fn lost_leave_is_not_replayed_or_transferred_to_a_successor() {
    if crate::isolate_handoff() {
        return;
    }
    use std::{
        io::{Read, Write},
        os::unix::net::UnixStream,
    };
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    open(&d, &root, start("child", "startup"));
    let c = lookup(&d, &root, "child").unwrap();
    let hook = event(
        "child",
        None,
        Event::SubagentStop {
            active: true,
            fork: false,
        },
    );
    let owner = socket::ping(&d.scratch, by()).unwrap();
    let request = Request::Native {
        settings: settings(&root),
        op: Operation::Leave {
            engine: None,
            expected: stamp(&d, Operation::Preflight, hook.clone(), true),
        },
        hook,
    };
    // Leave has the same frame on both transports. Lose the reply after
    // sending a complete packet on the server's original incarnation.
    let packet =
        socket::native::encode_request(&d.scratch, &owner.incarnation, &request, by()).unwrap();
    let mut pipe = UnixStream::connect(d.scratch.socket().unwrap()).unwrap();
    pipe.set_read_timeout(Some(Duration::from_secs(2))).unwrap();
    let mut length = [0; 4];
    pipe.read_exact(&mut length).unwrap();
    let n = u32::from_be_bytes(length) as usize;
    assert!(n <= 512);
    let mut greeting = vec![0; n];
    pipe.read_exact(&mut greeting).unwrap();
    assert_eq!(
        squeal_json::parse(std::str::from_utf8(&greeting).unwrap()).unwrap()[3],
        owner.incarnation.as_str()
    );
    pipe.write_all(&packet).unwrap();
    drop(pipe);
    let mark =
        |d: &Daemon| writer::snapshot(&d.scratch, StoreKind::Main, |tx| c.leave_stamp(tx)).unwrap();
    wait(|| mark(&d).is_some());
    let committed = mark(&d).unwrap();
    d.shutdown();
    let d = Daemon::start(&root);
    assert!(socket::call(&d.scratch, &owner, &request, by()).is_err());
    assert!(mark(&d).unwrap() == committed);
    d.shutdown();
}
