use super::*;

#[test]
fn one_preparer_wins_and_reverse_votes_apply_only_the_captured_effects() {
    let (_tmp, scratch, writers, route) = fixture();
    let book = Book::new(route, &writers);
    let a = book.enroll(consumer("a")).unwrap();
    let b = book.enroll(consumer("b")).unwrap();
    let cut = Barrier::new(2);
    let one = thread::scope(|s| {
        let race = || {
            cut.wait();
            book.reserve(&a, deadline())
        };
        let left = s.spawn(race);
        let right = race();
        match (left.join().unwrap(), right) {
            (Ok(lease), Err(Error::Busy)) | (Err(Error::Busy), Ok(lease)) => lease,
            _ => panic!("expected one winner"),
        }
    });
    let first = book.prepare(one, "shown failure".to_owned()).unwrap();
    let second = book
        .prepare(book.reserve(&b, deadline()).unwrap(), "peer".to_owned())
        .unwrap();
    // Newer evidence has already arrived when the delayed vote comes in.
    drop(
        book.synchronize(&a, deadline(), |tx| {
            tx.execute("INSERT INTO meta VALUES('latest','pass')", [])
        })
        .unwrap(),
    );
    for (pin, id, key) in [(&b, second, "b"), (&a, first, "a")] {
        let (lease, shown) = book.vote(pin, &id, true).unwrap().unwrap();
        drop(
            book.submit(&lease, StoreKind::Main, move |tx| {
                tx.execute("INSERT INTO meta VALUES(?,?)", [key, &shown])
            })
            .unwrap(),
        );
    }
    book.retire();
    book.fence().unwrap();
    let values = snapshot(&scratch, StoreKind::Main, |tx| {
        tx.prepare("SELECT value FROM meta ORDER BY rowid")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()
    })
    .unwrap();
    assert_eq!(values, ["pass", "peer", "shown failure"]);
    writers.close().unwrap();
}

#[test]
fn replacement_during_submission_invalidates_even_an_already_accepted_verdict() {
    let (_tmp, _scratch, writers, route) = fixture();
    let book = Book::new(route, &writers);
    let a = book.enroll(consumer("a")).unwrap();
    let id = book
        .prepare(book.reserve(&a, deadline()).unwrap(), "shown".to_owned())
        .unwrap();
    let (permit, _) = book.vote(&a, &id, true).unwrap().unwrap();
    let cut = Barrier::new(2);
    thread::scope(|s| {
        s.spawn(|| {
            cut.wait();
            cut.wait();
            for kind in StoreKind::ALL {
                assert!(matches!(
                    book.submit(&permit, kind, |_| Ok(())),
                    Err(Error::Stale)
                ));
            }
        });
        cut.wait();
        book.revoke(&a).unwrap();
        book.drain().unwrap();
        let mut replacement = consumer("a");
        replacement.action = Generation(format!("g{}", "2".repeat(32)));
        book.enroll(replacement).unwrap();
        cut.wait();
    });
    for kind in StoreKind::ALL {
        assert_eq!(writers.writer(kind).stats().commits, 0);
    }
    writers.close().unwrap();
}
