#[path = "history_wake/fixture.rs"]
mod fixture;
use fixture::*;
use squeal_hooks::stop::{Idle, Saved};

#[test]
fn pending_regression_survives_rejection_and_only_the_displayed_patch_lands() {
    let r = Rig::new();
    let p = r.end(Idle {
        owed: [("app\0x".into(), Saved::Key(Some("K".into())))].into(),
        revision: Some(1),
        ..Default::default()
    });
    r.sql("UPDATE known_states SET outcome='fail', validity='pending', fingerprint='A', summary='broken A'");
    for accepted in [false, true] {
        let lease = r.book.reserve(&p, by()).unwrap();
        let d = r.read().unwrap().prepared;
        let text = d.text.unwrap();
        let s = text.as_str().unwrap();
        assert!(s.contains("PASS -> FAIL") && s.contains("pending"), "{s}");
        assert!(d.vote && d.bundle.tests.as_ref().unwrap().advance.is_none());
        let id = r.book.offer(lease, d.bundle).unwrap();
        if accepted {
            r.sql("UPDATE known_states SET outcome='pass', fingerprint=NULL, summary=NULL");
        }
        let vote = r.book.verdict(&p, &id, accepted, 11, by()).unwrap();
        assert_eq!(vote.is_some(), accepted);
        r.inspect(|tx| {
            assert_eq!(r.consumer.turn(tx)?.idle.is_none(), accepted);
            let told = r.consumer.view(tx)?.told(1).unwrap();
            assert_eq!(told.fingerprint.as_deref(), accepted.then_some("A"));
            Ok(())
        });
    }
    r.close();
}
