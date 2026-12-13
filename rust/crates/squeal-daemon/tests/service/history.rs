use super::*;
use crate::service::{HistoryAccess, HistoryRequest};

#[test]
fn a_completed_projection_cannot_survive_even_a_transient_engine() {
    let f = Fixture::new();
    let s = &f.service;
    let hook = prepare("main", Some(open(s, &f.settings)));
    let reply = HistoryAccess(s).admit(
        &f.settings,
        &hook,
        HistoryRequest::Prepare(None),
        end(),
        |ctx| {
            assert_eq!(s.stats()["roots"].as_array().unwrap().len(), 0);
            let (_, pin) = ctx.pins.as_ref().unwrap();
            let lease = ctx.book.reserve(pin, end()).unwrap();
            let id = f.register();
            s.unregister(&f.settings.root, &id, end()).unwrap();
            assert_eq!(ctx.book.release(lease), Err(receipts::Error::Stale));
            Ok(object! {})
        },
    );
    assert_eq!(reply, Err(Refusal::Conflict));
}
