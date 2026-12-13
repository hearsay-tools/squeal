use super::*;

#[test]
fn malformed_or_foreign_packets_do_not_reach_the_desk() {
    let (tmp, scratch, lock) = fixture();
    let (other, _) = initialized();
    let root = tmp.path().canonicalize().unwrap();
    let desk = Arc::new(Desk(
        settings_for(root.to_str().unwrap()),
        AtomicUsize::new(0),
    ));
    let server = Server::bind(&scratch, &lock, desk.clone()).unwrap();
    server.ready();
    let packet = |tag, path: &std::path::Path, op| {
        request(
            tag,
            VERSION,
            scratch.clone_id(),
            server.incarnation(),
            3000,
            array![
                path.to_str().unwrap(),
                "/home",
                "/git",
                "/node",
                "/bundle",
                array![],
                op
            ],
        )
    };
    let reject = |bytes: Vec<u8>| {
        let mut stream = raw(&scratch);
        stream.write_all(&bytes).unwrap();
        closed(&mut stream);
    };
    let h = prompt().encode().unwrap();
    let flight = array!["preflight", Value::Null, h.clone()];
    for tag in [9, 10, 11] {
        reject(packet(tag, &root, flight.clone()));
    }
    reject(packet(
        12,
        &other.path().canonicalize().unwrap(),
        flight.clone(),
    ));
    reject(packet(12, &root.join("."), flight));
    for op in [
        array!["preflight", h.clone()],
        array!["preflight", history(), h.clone()],
        array!["leave", child(false).encode().unwrap()],
        array!["recordWait", slow().encode().unwrap()],
        array![
            "leave",
            Value::Null,
            "missing",
            child(false).encode().unwrap()
        ],
        array![
            "recordWait",
            Value::Null,
            "paired",
            slow().encode().unwrap()
        ],
        array![
            "leave",
            Value::Null,
            array![generation().0, "0", Value::Null],
            child(true).encode().unwrap()
        ],
        array![
            "recordWait",
            Value::Null,
            array![generation().0, "0", Value::Null],
            h.clone()
        ],
        array!["privateVerdict", vote(true).encode().unwrap()],
        array!["observe", h.clone()],
        array!["observe", vote(true).encode().unwrap()],
        array!["observe", history(), h.clone()],
        array!["control", history(), h.clone()],
        array!["control", "de".repeat(16), vote(false).encode().unwrap()],
        array!["admit", history(), "missing", h.clone()],
        array![
            "admit",
            Value::Null,
            "missing",
            object! {"fresh" => true},
            h.clone()
        ],
        array!["admit", Value::Null, Value::Null, h.clone()],
        array![
            "preflight",
            Value::Null,
            super::super::hooks::end().encode().unwrap()
        ],
        array![
            "preflight",
            Value::Null,
            array![2, "codex", "s", "main", h[4].clone()]
        ],
    ] {
        reject(packet(12, &root, op));
    }
    for turn in [
        "+1".into(),
        "01".into(),
        "-1".into(),
        "18446744073709551616".into(),
        Value::Int(0),
        Value::Null,
    ] {
        reject(packet(
            12,
            &root,
            array![
                "admit",
                Value::Null,
                array![generation().0, turn, Value::Null],
                h.clone()
            ],
        ));
    }
    assert_eq!(desk.1.load(SeqCst), 0);
    server.close().unwrap();
}

#[test]
fn only_absent_preflight_can_authorize_launch_and_mutations_echo_the_exact_turn() {
    for (op, hook, expected) in [
        (Op::EnginePreflight("ab".repeat(16)), prompt(), stamp(false)),
        (
            Op::Leave {
                engine: None,
                expected: stamp(false),
            },
            child(false),
            stamp(true),
        ),
        (
            Op::RecordWait {
                engine: None,
                expected: stamp(false),
            },
            slow(),
            stamp(false),
        ),
    ] {
        let accepts = |eligible, stamp| {
            Response::Prelude {
                eligible,
                stamp: Some(stamp),
            }
            .encode(&op, &hook)
            .is_ok()
        };
        assert!(accepts(false, expected.clone()));
        assert!(!accepts(true, expected.clone()));
        if matches!(op, Op::EnginePreflight(_)) {
            continue;
        }
        let mut moved = expected.clone();
        moved.turn -= 1;
        assert!(!accepts(false, moved));
        let mut renewed = expected;
        renewed.generation = Generation(format!("g{}", "cd".repeat(16)));
        assert!(!accepts(false, renewed));
    }
}
