use super::*;
use StoreKind::Main;

fn attempt(
    r: &Rig,
    p: &Pin,
    c: &consumers::Pin,
    guard: Guard,
    revision: u64,
) -> std::result::Result<Pin, Error> {
    r.book.immediate(
        p,
        c,
        Action::TakeHold {
            holds: 0,
            handoff_ms: 50,
            revision,
        },
        end(),
        move |tx| guard.revalidate(tx),
    )
}

#[test]
#[ignore = "requires paired Node executables"]
fn old_take_hold_cannot_cross_withdrawal_or_a_changed_view_even_at_the_same_revision() {
    let (r, p, c) = recorded(RED);
    let p = r.handoff(&p, &c);
    let capture = || {
        r.facts(&c, stopped(), |s| {
            let f = s.facts.unwrap();
            assert_eq!(f.required().untold_tests, ["suite"]);
            (s.guard, f.view(None).revision)
        })
    };
    let (guard, revision) = capture();
    r.sql(
        Main,
        "UPDATE main.test_file_keys SET key=NULL;
        UPDATE main.known_states SET validity='stale'",
    );
    assert!(matches!(
        attempt(&r, &p, &c, guard, revision),
        Err(Error::Stale)
    ));
    r.sql(
        Main,
        "UPDATE main.test_file_keys SET key=(SELECT key FROM results LIMIT 1);
        UPDATE main.known_states SET validity='current'",
    );
    let (guard, revision) = capture();
    r.sql(
        Main,
        "INSERT OR REPLACE INTO consumer_views
        (worktree_id,session_id,agent_id,check_id,outcome,fingerprint,told_at)
        SELECT '@wt','s','main',check_id,'fail',replace(fingerprint,'<port>','334'),45
        FROM known_states WHERE outcome='fail'",
    );
    assert!(matches!(
        attempt(&r, &p, &c, guard, revision),
        Err(Error::Stale)
    ));
    r.facts(&c, stopped(), |s| {
        let f = s.facts.unwrap();
        assert!(f.fast.current_failure && f.untold_indices().is_empty());
        assert_eq!(f.view(None).holds, 0);
    });
    r.sql(
        Main,
        "UPDATE consumer_views SET fingerprint='different' WHERE outcome='fail'",
    );
    let (guard, revision) = capture();
    let p = attempt(&r, &p, &c, guard, revision).unwrap();
    let turn = r.read(|tx| c.turn(tx));
    assert!(turn.idle.is_none() && turn.holds == 1);
    let lease = r.book.reserve(&p, end()).unwrap();
    let draft = r
        .observe(
            &c,
            Mode::RecordedStop(&r.env),
            stopped(),
            Plan::Both(news(Event::Stop, Some(revision as i64))),
            |s| s.delta.unwrap().prepared,
        )
        .unwrap();
    assert!(draft.vote);
    let text = draft.text.as_ref().unwrap().as_str().unwrap();
    assert!(text.contains("workspace not verified."), "{text}");
    assert!(!text.contains("Known failures: 0"));
    let id = r.book.offer(lease, draft.bundle).unwrap();
    assert!(r.book.verdict(&p, &id, false, 61, end()).unwrap().is_none());
    r.facts(&c, stopped(), |s| {
        assert_eq!(s.facts.unwrap().view(None).holds, 1);
        assert_eq!(s.untold.len(), 1);
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn fast_with_news_charges_only_on_acceptance_and_never_replans_at_vote() {
    let (r, p, c) = recorded(RED);
    let mode = Mode::RecordedStop(&r.env);
    for plan in [
        Plan::News(news(Event::Stop, None)),
        Plan::Both(news(Event::Prompt, None)),
        Plan::Both(news(Event::Stop, Some(999))),
    ] {
        assert!(r.observe(&c, mode, down(), plan, |_| ()).is_err());
    }
    r.sql(
        Main,
        "INSERT INTO main.test_file_keys VALUES('@wt','app','pending.test.mjs','K',1,'queued')",
    );
    for yes in [false, true] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let bundle = r
            .observe(&c, mode, down(), Plan::Both(news(Event::Stop, None)), |s| {
                let f = s.facts.unwrap();
                assert_eq!(f.required().open_tests, ["suite"]);
                assert!(f.fast.current_failure && f.fast.block_known);
                assert_eq!(s.untold.len(), 1);
                let d = s.delta.unwrap();
                assert!(d.prepared.vote && d.missing.is_empty());
                assert!(d.status.known.iter().all(|k| k.validity == Validity::Stale));
                r.read(|tx| {
                    d.prepared
                        .bundle
                        .count_at_stop(tx, 0, |tx| s.guard.revalidate(tx))
                })
            })
            .unwrap();
        let id = r.book.offer(lease, bundle).unwrap();
        if yes {
            r.sql(
                Main,
                "UPDATE main.test_file_keys SET key=NULL;
        UPDATE main.known_states SET validity='stale'",
            );
        }
        assert_eq!(
            r.book.verdict(&p, &id, yes, 62, end()).unwrap().is_some(),
            yes
        );
        assert_eq!(r.read(|tx| c.turn(tx)).holds, i64::from(yes));
    }
    r.sql(
        Main,
        "UPDATE main.test_file_keys SET key=(SELECT key FROM results LIMIT 1) WHERE path='x.test.mjs';
        UPDATE main.known_states SET validity='current'",
    );
    r.facts(&c, down(), |s| assert!(s.untold.is_empty()));
}
