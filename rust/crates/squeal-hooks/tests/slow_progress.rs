use squeal_hooks::{Harness, stop::*};

fn offline() -> View<'static> {
    View {
        idle: true,
        handoff_ms: Some(100),
        daemon: Daemon::Down,
        ..View::default()
    }
}

fn open<'a>(groups: &'a [&'a str]) -> Required<'a> {
    Required {
        tests: &["a", "b"],
        open_tests: groups,
        ..Required::default()
    }
}

#[test]
fn first_arrival_does_not_repeat_skipped_names_or_restart_the_group_clock() {
    for (at, first, next, by_ms) in [
        (100, "a", "b", 500),
        (100, "b", "a", 500),
        (350, "a", "b", 750),
    ] {
        let both = open(&["a", "b"]);
        let mut original = Slow::begin(Harness::Codex, 0, 0, 400., &both).unwrap();
        assert!(matches!(
            original.poll(at, &offline(), &open(&[first])),
            SlowAction::Pending(_)
        ));
        let progress = original.clone().into_progress().unwrap();
        let mut moved = progress
            .restore(
                Harness::Codex,
                0,
                400.,
                400,
                &View {
                    turn: 7,
                    ..offline()
                },
                &both,
            )
            .unwrap();
        let mut live = View {
            endpoint: true,
            daemon: Daemon::Up,
            ..offline()
        };
        let expected = SlowAction::Request {
            groups: vec![next],
            by_ms,
        };
        for (slow, turn) in [(&mut original, 0), (&mut moved, 7)] {
            live.turn = turn;
            assert_eq!(slow.poll(400, &live, &both), expected);
            if by_ms > 500 {
                assert_eq!(
                    slow.poll(500, &live, &both),
                    SlowAction::Pending(Pending {
                        by_ms,
                        retry_ms: 250
                    })
                );
            }
            assert!(matches!(
                slow.poll(by_ms, &live, &both),
                SlowAction::TakeTurn(Hold {
                    waited_ms: Some(400.),
                    ..
                })
            ));
        }
    }
}
