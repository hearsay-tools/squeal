use super::*;
use crate::socket::native::{self, Route};

fn missing() -> Operation {
    Operation::Admit {
        engine: None,
        prior: Prior::Missing,
    }
}

fn pending() -> (Fixture, Hook) {
    let f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"stop":{"waitMs":1500}}"#,
    )
    .unwrap();
    stopped(&f);
    write(&f, PENDING);
    (f, main(false))
}

#[test]
fn peer_grace_ends_once_without_a_receipt() {
    let (f, h) = pending();
    let (route, reply) = native_hook(&f, &h, missing()).unwrap();
    assert!(route == Route::Unbound);
    let Reply::Pending {
        wait,
        retry_ms: 1..=100,
    } = reply
    else {
        panic!("expected grace")
    };
    assert!(turn(&f, &h).is_none());
    write(&f, "DELETE FROM test_file_keys");
    let poll = Hook {
        action: Action::Poll(wait),
        ..h.clone()
    };
    let (route, reply) = native_hook(&f, &poll, Operation::Observe).unwrap();
    assert!(matches!(route, Route::History(_)));
    paid(&f.service.scratch, key(&f, &h), reply);
    assert!(native_hook(&f, &poll, Operation::Observe).is_err());
    assert!(native_hook(&f, &h, missing()).is_err());
}

fn paid(scratch: &crate::scratch::Scratch, key: Key, reply: Reply) {
    let Reply::Answer {
        generation: Some(g),
        report: None,
        answer: Answer::Silent,
    } = reply
    else {
        panic!("expected immediate End")
    };
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let c = key.resolve(tx)?.unwrap();
        assert!(c.generation() == &g);
        assert!(c.turn(tx)?.idle.is_some());
        assert!(crate::context::owed(tx, &c)?.is_none());
        Ok(())
    })
    .unwrap();
}

#[test]
fn private_git_returns_only_the_committed_opening() {
    let mut f = Fixture::new();
    fs::write(
        f.settings.root.join("squeal.config.json"),
        r#"{"checks":[{"name":"suite","runner":"vitest","at":"stop"}]}"#,
    )
    .unwrap();
    stopped(&f);
    let h = main(false);
    let key = key(&f, &h);
    let scratch = f.service.scratch.clone();
    let request = Request::Native {
        settings: f.settings.clone(),
        hook: h,
        op: missing(),
    };
    let _dir = std::mem::replace(&mut f._tmp, tempfile::tempdir().unwrap());
    drop(f);
    let token = "0".repeat(32);
    let (frame, offer) =
        crate::service::private::dispatch(&scratch, &token, &request, end()).unwrap();
    assert!(offer.is_none());
    let Native::Hook {
        route: Route::Private,
        reply,
    } = native::decode_reply(&token, &request, &frame[4..])
        .unwrap()
        .unwrap()
    else {
        panic!("expected private answer")
    };
    paid(&scratch, key, reply);
}
