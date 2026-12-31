//! The real inherited dispatch, seeded with 195's scratch history.
use super::*;
use crate::{
    service::private,
    socket::native::{self, Operation, Prior, Route},
};

const TOKEN: &str = "abcdabcdabcdabcdabcdabcdabcdabcd";

struct Wait {
    _dir: tempfile::TempDir,
    scratch: Scratch,
    pin: consumers::Pin,
    request: Request,
    before: (i64, Option<i64>),
}

impl Wait {
    fn new(change: &str) -> Self {
        let mut f = Fixture::new();
        let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
        let (pin, stamp) = s.read(|tx, c| Ok((c.clone(), c.turn_stamp(tx)?.stamp(None))));
        let request = Request::Native {
            settings: f.settings.clone(),
            op: Operation::Admit {
                engine: None,
                prior: Prior::Expected(stamp),
            },
            hook: s.hook(s.wait()),
        };
        sql(&f, change);
        let before = s.contact();
        Self {
            _dir: std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap()),
            scratch: f.service.scratch.clone(),
            pin,
            request,
            before,
        }
    }

    fn dispatch(&self) -> Result<private::Output, Refusal> {
        let end = Instant::now() + Duration::from_secs(2);
        let packet = native::encode_request(&self.scratch, TOKEN, &self.request, end).unwrap();
        let (request, by) = native::decode_request(&self.scratch, TOKEN, &packet[4..]).unwrap();
        private::dispatch(&self.scratch, TOKEN, &request, by.min(end))
    }

    fn contact(&self) -> (i64, Option<i64>) {
        writer::snapshot(&self.scratch, StoreKind::Main, |tx| {
            tx.query_row(
                "SELECT last_seen_at,last_delivered_at FROM consumers WHERE session_id='s'",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
        .unwrap()
    }
}

#[test]
fn guarded_trim_returns_only_a_checked_pair_delay_and_closes_the_owner() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut w = Wait::new("UPDATE main.test_file_keys SET key='L'");
    let (frame, held) = w.dispatch().unwrap();
    assert!(held.is_none());
    assert_eq!(w.before, w.contact());
    let body = &frame[4..];
    assert_eq!(
        native::idle::decode(TOKEN, &w.request, body).unwrap(),
        Some(Duration::from_millis(250))
    );
    assert!(native::decode_reply(TOKEN, &w.request, body).is_err());
    assert!(native::idle::decode(&"e".repeat(32), &w.request, body).is_err());
    let raw = std::str::from_utf8(body).unwrap();
    for suffix in ["0]", "251]", "250,1]", "250.5]", "250,null]"] {
        let invalid = raw.replace("250]", suffix);
        assert!(native::idle::decode(TOKEN, &w.request, invalid.as_bytes()).is_err());
    }
    writer::snapshot(&w.scratch, StoreKind::Main, |tx| {
        assert!(w.pin.turn(tx)?.idle.unwrap().files.is_empty());
        Ok(())
    })
    .unwrap();
    drop(ServerGuard::acquire(&w.scratch).unwrap());
    let Request::Native {
        op: Operation::Admit {
            prior: Prior::Expected(stamp),
            ..
        },
        ..
    } = &mut w.request
    else {
        unreachable!()
    };
    stamp.turn += 1;
    assert!(native::idle::decode(TOKEN, &w.request, body).is_err());
    assert!(matches!(w.dispatch(), Err(Refusal::Conflict)));
}

#[test]
fn timeout_with_owed_red_touches_seen_without_waking_or_paying() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let mut w = Wait::new(RED);
    let Request::Native {
        hook: Hook {
            action: Action::Prepare(p),
            ..
        },
        ..
    } = &mut w.request
    else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap() - 10_100;
    p.event = Event::Wait { timeout_ms: 10_000 };
    let (frame, held) = w.dispatch().unwrap();
    assert!(held.is_none());
    assert!(matches!(
        native::decode_reply(TOKEN, &w.request, &frame[4..])
            .unwrap()
            .unwrap(),
        native::Reply::Hook {
            route: Route::Private,
            reply: Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        }
    ));
    let after = w.contact();
    assert!(after.0 > w.before.0 && after.1 == w.before.1);
    writer::snapshot(&w.scratch, StoreKind::Main, |tx| {
        assert!(!w.pin.turn(tx)?.idle.unwrap().files.is_empty());
        Ok(())
    })
    .unwrap();
}

#[test]
fn suspended_wake_needs_the_exact_vote_and_turn() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    let w = Wait::new(RED);
    for accepted in [false, true] {
        let (frame, held) = w.dispatch().unwrap();
        let native::Reply::Hook {
            route: Route::Private,
            reply:
                Reply::Answer {
                    report: Some(report),
                    answer: Answer::Wake(text),
                    ..
                },
        } = native::decode_reply(TOKEN, &w.request, &frame[4..])
            .unwrap()
            .unwrap()
        else {
            panic!("held wake")
        };
        assert!(text.as_str().unwrap().contains("PASS -> FAIL"));
        let Request::Native { settings, hook, .. } = &w.request else {
            unreachable!()
        };
        let vote = Request::Native {
            settings: settings.clone(),
            op: Operation::PrivateVerdict,
            hook: Hook {
                action: Action::Verdict { report, accepted },
                ..hook.clone()
            },
        };
        held.unwrap()
            .verdict(
                &w.scratch,
                &w.request,
                &vote,
                Instant::now() + Duration::from_secs(2),
            )
            .unwrap();
        writer::snapshot(&w.scratch, StoreKind::Main, |tx| {
            assert_eq!(w.pin.turn(tx)?.idle.is_none(), accepted);
            assert_eq!(
                w.pin.view(tx)?.told(1).unwrap().fingerprint.as_deref(),
                accepted.then_some("A")
            );
            Ok(())
        })
        .unwrap();
    }
    assert!(matches!(w.dispatch(), Err(Refusal::Conflict)));
}
