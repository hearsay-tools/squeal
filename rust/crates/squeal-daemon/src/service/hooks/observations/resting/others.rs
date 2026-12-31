//! 032-995: what one session does to the Stop of another on a resting root.
use super::*;
use crate::hook_read::BEFORE_SIDES;
use squeal_hooks::{Lifecycle, Origin};

/// Two sessions are owed the same failure, then the root loses its engine.
fn both(harness: Harness) -> (Case, [(Hook, Stamp); 2]) {
    let c = live(harness, 10000, RED);
    let open = Hook {
        harness,
        session: "t".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: Origin::Start {
                source: Some("startup".into()),
            },
        },
    };
    let request = checked_request(&c.f.service, &c.f.settings, open);
    c.f.service.dispatch(request, end()).unwrap();
    let (c, slow, stamp) = rested(c);
    let other = Hook {
        session: "t".into(),
        ..slow.clone()
    };
    let turn = history(&c, &other, |ctx| {
        let consumer = &ctx.pins.as_ref().unwrap().0;
        let turn = writer::snapshot(ctx.scratch, StoreKind::Main, |tx| consumer.turn_stamp(tx));
        Ok(turn.unwrap().stamp(None))
    })
    .unwrap();
    (c, [(slow, stamp), (other, turn)])
}

/// The other session's Stop took the turn of the whole root, so it waited as
/// long as the store did, and past its own time it said nothing.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_does_not_wait_for_the_stalled_vote_of_another_session() {
    for harness in BOTH {
        let (c, [(slow, stamp), (other, turn)]) = both(harness);
        let report = failure(stop(&c, &slow, stamp));
        let (voted, (told, writing)) = during_write(
            &c,
            || vote(&c, &slow, report, true),
            || {
                let told = stop(&c, &other, turn);
                (told, c.f.service.writers[0].stats().depth > 0)
            },
        );
        failure(told);
        assert!(writing, "the Stop waited for the vote");
        voted.expect("vote lost to another session");
        next_turn(&c, &slow, false);
    }
}

/// Another session's vote or start reached the store during the read, and the
/// Stop ended without a word.
#[test]
#[ignore = "requires paired Node executables"]
fn a_stop_reads_again_when_the_store_moves() {
    for harness in BOTH {
        let (c, slow, stamp) = owed(harness);
        let (writer, id) = (c.f.service.writers[0].clone(), c.id.clone());
        BEFORE_SIDES.set(Some(Box::new(move || {
            let touch = Job::new(id, Priority::Edit, |tx| {
                tx.execute("UPDATE main.known_states SET outcome=outcome", [])
            });
            let mut ticket = writer.submit(touch).unwrap();
            wait(|| match ticket.poll() {
                None => false,
                Some(writer::Completion::Committed(n)) => n > 0,
                _ => panic!("the store refused the write"),
            });
        })));
        let told = failure(stop(&c, &slow, stamp));
        assert!(BEFORE_SIDES.take().is_none());
        vote(&c, &slow, told, true).unwrap();
        next_turn(&c, &slow, false);
    }
}
