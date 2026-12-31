use super::*;
use squeal_daemon::{
    consumers::{Change, Entry},
    settlement::{Contact, Tests},
};
use squeal_engine::outcomes::Outcome;

impl Rig {
    pub(super) fn times(&self, session: &str) -> (i64, Option<i64>) {
        self.read(|tx| {
            tx.query_row(
                "SELECT last_seen_at,last_delivered_at FROM consumers WHERE session_id=?",
                [session],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
        })
    }
    fn producer(&self, outcome: &'static str) {
        let root = self.root.clone();
        self.write(move |tx| {
            tx.execute(
                "INSERT OR IGNORE INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                 VALUES(1,'test','app','x','one',0,1)", [],
            )?;
            tx.execute(
                "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,fingerprint)
                 VALUES(?1,1,?2,'current',CASE WHEN ?2='fail' THEN 'F' END)
                 ON CONFLICT(worktree_id,check_id) DO UPDATE SET
                 outcome=excluded.outcome,fingerprint=excluded.fingerprint",
                rusqlite::params![root, outcome],
            )?;
            Ok(())
        });
    }
    fn offer_failure(&self, pin: &Pin, c: &consumers::Pin) -> squeal_hooks::ReportId {
        let lease = self.book.reserve(pin, end()).unwrap();
        let bundle = self.read(|tx| {
            let mut shown = Bundle::new(c).heard(tx, true)?;
            shown.tests = Some(Tests {
                view: c.view(tx)?,
                updates: vec![(
                    1,
                    Some(Entry {
                        outcome: Outcome::Fail,
                        fingerprint: Some("F".into()),
                        told_at: 2,
                    }),
                )],
                advance: None,
            });
            Ok(shown)
        });
        self.book.offer(lease, bundle).unwrap()
    }
    fn told(&self, c: &consumers::Pin) -> Entry {
        self.read(|tx| Ok(c.view(tx)?.told(1).unwrap()))
    }
}

#[test]
fn lost_peek_consumes_nothing_then_accepts_exact_failure_not_newer_pass() {
    let r = Rig::new();
    r.producer("pass");
    let (pin, c) = r.register("a");
    r.producer("fail");
    let prepare = || r.offer_failure(&pin, &c);
    let lost = prepare();
    assert!(
        r.book
            .verdict(&pin, &lost, false, 3, end())
            .unwrap()
            .is_none()
    );
    assert_eq!(r.told(&c).outcome, Outcome::Pass);
    assert_eq!(r.times("a"), (1, None));
    assert!(r.read(|tx| c.turn(tx)).idle.is_some());
    let id = prepare();
    r.producer("pass");
    let next = r
        .book
        .verdict(&pin, &id, true, 5, end())
        .unwrap()
        .unwrap()
        .pin;
    assert!(matches!(
        r.book.verdict(&next, &id, true, 6, end()),
        Err(Error::Stale)
    ));
    assert_eq!(r.told(&c).fingerprint.as_deref(), Some("F"));
    assert_eq!(r.times("a"), (5, Some(5)));
    let lease = r.book.reserve(&next, end()).unwrap();
    let mut recovered = Bundle::new(&c);
    recovered.tests = Some(Tests {
        view: r.read(|tx| c.view(tx)),
        updates: vec![(
            1,
            Some(Entry {
                outcome: Outcome::Pass,
                fingerprint: None,
                told_at: 7,
            }),
        )],
        advance: Some(7),
    });
    recovered.contact = Contact::Delivered;
    let id = r.book.offer(lease, recovered).unwrap();
    r.book.verdict(&next, &id, true, 8, end()).unwrap();
    assert_eq!(r.told(&c).outcome, Outcome::Pass);
    assert_eq!(r.times("a"), (8, Some(8)));
}

#[test]
fn reverse_votes_preserve_peer_slots_and_silent_contact_is_conditional() {
    let r = Rig::new();
    let (a, ca) = r.register("a");
    let (b, cb) = r.register("b");
    let effects = |c: &consumers::Pin, n| {
        r.read(|tx| {
            let mut bundle = Bundle::new(c);
            bundle.patches = vec![c.patch(tx, Change::Late(n))?];
            bundle.contact = Contact::Seen;
            Ok(bundle)
        })
    };
    let offer = |p: &Pin, c: &consumers::Pin, n| {
        r.book
            .offer(r.book.reserve(p, end()).unwrap(), effects(c, n))
            .unwrap()
    };
    let first = offer(&a, &ca, 10);
    let second = offer(&b, &cb, 20);
    assert!(matches!(
        r.book.verdict(&a, &second, true, 2, end()),
        Err(Error::Stale)
    ));
    r.book.verdict(&b, &second, true, 3, end()).unwrap();
    r.book.verdict(&a, &first, true, 4, end()).unwrap();
    for (c, n) in [(&ca, 10), (&cb, 20)] {
        r.read(|tx| {
            assert_eq!(c.read(tx, Slot::Late)?.stored().unwrap().as_i64(), Some(n));
            Ok(())
        });
    }
    let lease = r.book.reserve(&a, end()).unwrap();
    let silent = effects(&ca, 11);
    let who = ca.clone();
    let ended = cb.clone();
    r.write(move |tx| {
        assert!(ended.end(tx, 6)?);
        consumers::apply(tx, &[who.patch(tx, Change::Late(12))?])
    });
    assert!(matches!(
        r.book.silent(lease, silent, 7, end(), |_| Ok(true)),
        Err(Error::Stale)
    ));
    assert_eq!(r.times("a"), (4, None));
    let lease = r.book.reserve(&a, end()).unwrap();
    r.book
        .silent(lease, effects(&ca, 13), 8, end(), |_| Ok(true))
        .unwrap();
    assert_eq!(r.times("a"), (8, None));
    r.read(|tx| {
        assert!(!cb.current(tx)?);
        assert_eq!(
            ca.read(tx, Slot::Late)?.stored().unwrap().as_i64(),
            Some(13)
        );
        Ok(())
    });
}

#[test]
fn rejects_oversize_and_foreign_marks_before_issuing_an_id() {
    let r = Rig::new();
    let (p, c) = r.register("a");
    let (_, other) = r.register("b");
    for (owner, n, expected) in [(&other, 1, Error::Stale), (&c, 32 << 20, Error::TooLarge)] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let mut effects = Bundle::new(&c);
        effects
            .patches
            .push(r.read(|tx| owner.patch(tx, Change::Commit("x".repeat(n).into()))));
        assert!(matches!(r.book.offer(lease,effects),Err(e) if e==expected));
    }
    let lease = r.book.reserve(&p, end()).unwrap();
    let mut wrong = Bundle::new(&c);
    wrong.tests = Some(Tests {
        view: r.read(|tx| other.view(tx)),
        updates: vec![],
        advance: None,
    });
    assert!(matches!(r.book.offer(lease, wrong), Err(Error::Stale)));
    r.book.reserve(&p, end()).unwrap();
}

#[test]
fn owed_cleanup_needs_positive_vote_and_rolls_back_with_the_clear() {
    use squeal_daemon::settlement::Cleanup;
    let r = Rig::new();
    let (a, c) = r.register("A");
    let read = || r.read(|tx| Ok(c.read(tx, Slot::RegistrationOwed)?.primer()));
    let capture = |cleanup: Cleanup| {
        Bundle::new(&c)
            .registration(
                r.read(|tx| Ok(c.read(tx, Slot::RegistrationOwed)?.clear())),
                cleanup,
            )
            .unwrap()
    };
    let forget: Cleanup = |tx, c| {
        assert!(c.read(tx, Slot::RegistrationOwed)?.stored().is_none());
        tx.execute("INSERT INTO meta VALUES('forgotten','yes')", [])?;
        Ok(())
    };
    let offer = |cleanup| {
        r.book
            .offer(r.book.reserve(&a, end()).unwrap(), capture(cleanup))
            .unwrap()
    };
    let id = offer(forget);
    r.book.verdict(&a, &id, false, 2, end()).unwrap();
    assert!(matches!(
        r.book.silent(
            r.book.reserve(&a, end()).unwrap(),
            capture(forget),
            2,
            end(),
            |_| Ok(true)
        ),
        Err(Error::Stale)
    ));
    assert_eq!(read(), Some(false));
    let id = offer(|tx, _| {
        tx.execute("INSERT INTO meta VALUES('forgotten','oops')", [])?;
        Err(rusqlite::Error::InvalidQuery)
    });
    assert!(matches!(
        r.book.verdict(&a, &id, true, 3, end()),
        Err(Error::RolledBack)
    ));
    assert_eq!(read(), Some(false));
    let id = offer(forget);
    r.book.verdict(&a, &id, true, 4, end()).unwrap();
    assert_eq!(read(), None);
    assert_eq!(
        r.read(
            |tx| tx.query_row("SELECT value FROM meta WHERE key='forgotten'", [], |row| {
                row.get::<_, String>(0)
            })
        ),
        "yes"
    );
}

#[test]
fn a_resume_behind_a_busy_writer_expires_without_paying_or_losing_news() {
    let r = Rig::new();
    r.producer("pass");
    let (pin, c) = r.register("a");
    let pin = r
        .book
        .immediate(&pin, &c, Action::Resume, end(), |_| Ok(true))
        .unwrap();
    r.producer("fail");
    let release = super::sides::pause(&r, StoreKind::Main);
    let lease = r.book.reserve(&pin, end()).unwrap();
    let by = Instant::now() + Duration::from_millis(150);
    assert!(matches!(
        r.book
            .immediate_reserved(lease, &c, Action::Resume, by, |_| Ok(true)),
        Err(Error::Expired)
    ));
    release.send(()).unwrap();
    r.book.drain().unwrap();
    assert_eq!(r.times("a"), (1, None));
    assert_eq!(r.told(&c).outcome, Outcome::Pass);
    let report = r.offer_failure(&pin, &c);
    assert!(matches!(
        r.book
            .immediate(&pin, &c, Action::Resume, end(), |_| Ok(true)),
        Err(Error::Busy)
    ));
    r.book
        .verdict(&pin, &report, true, 5, end())
        .unwrap()
        .unwrap();
    assert_eq!(r.told(&c).outcome, Outcome::Fail);
    assert!(matches!(
        r.book.verdict(&pin, &report, true, 6, end()),
        Err(Error::Stale)
    ));
}
