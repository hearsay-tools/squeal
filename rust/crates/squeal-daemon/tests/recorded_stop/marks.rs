use super::*;

// A tier change alone is silent. Make both subsequent prompts carry other
// news, so omission on the second really means the remedy was paid once.
pub(super) fn stale_boundaries(
    r: &Rig,
    mut p: Pin,
    c: &consumers::Pin,
    slot: Slot,
    group: &str,
    expected: &str,
) {
    r.sql(
        Main,
        "UPDATE main.known_states SET validity='stale'; UPDATE main.test_file_keys SET key=NULL",
    );
    let before = mark(r, c, slot);
    assert_ne!(before.as_deref(), Some(expected));
    p = quiet(r, &p, c);
    assert_eq!(mark(r, c, slot), before);
    for first in [true, false] {
        r.sql(
            Main,
            "UPDATE consumer_views SET fingerprint='other' WHERE outcome='fail'",
        );
        let lease = r.book.reserve(&p, end()).unwrap();
        let draft = r
            .observe(
                c,
                Mode::History(&r.env),
                stopped(),
                Plan::News(news(Event::Prompt, None)),
                |s| s.delta.unwrap().prepared,
            )
            .unwrap();
        let text = draft.text.unwrap().as_str().unwrap().to_owned();
        assert!(text.contains("FAIL  "), "{text}");
        assert_eq!(text.contains("1 not run at revision"), first, "{text}");
        assert_eq!(
            text.contains(&format!("`squeal run {group} --wait 60000`")),
            first,
            "{text}"
        );
        let id = r.book.offer(lease, draft.bundle).unwrap();
        p = r
            .book
            .verdict(&p, &id, true, 66, end())
            .unwrap()
            .unwrap()
            .pin;
        assert_eq!(mark(r, c, slot).as_deref(), Some(expected));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn slow_pending_then_matched_is_paid_only_for_the_accepted_cut() {
    let (r, p, c) = recorded(RED);
    fs::write(
        r.env.root().join("squeal.config.json"),
        r#"{
        "nodeTest":[{"name":"app","include":["**/*.test.mjs"]}],
        "slow":{"include":["**/x.test.mjs"]},
        "complexity":{"enabled":true},"lint":{"enabled":true}
    }"#,
    )
    .unwrap();
    r.sql(
        Main,
        "UPDATE main.known_states SET validity='pending',pending_phase='running'",
    );
    let (text, id) = offer(&r, &p, &c);
    assert!(
        text.contains("Slow tier:") && text.contains("1 pending"),
        "{text}"
    );
    let p = r
        .book
        .verdict(&p, &id, true, 61, end())
        .unwrap()
        .unwrap()
        .pin;
    let pending = mark(&r, &c, Slot::SlowTier);
    assert_eq!(pending.as_deref(), Some("[1,0,1,0,null,null]"));
    r.sql(
        Main,
        "UPDATE main.known_states SET validity='current',pending_phase=NULL",
    );
    mixed(&r);
    let (text, id) = offer(&r, &p, &c);
    assert!(
        text.contains("Slow tier: 1 test file listed; 0 pending")
            && text.contains("Listed test files: 1 matched"),
        "{text}"
    );
    assert!(
        !text.contains("current") && !text.contains("not run"),
        "{text}"
    );
    assert_eq!(text.matches("`squeal run --slow --wait 60000`").count(), 1);
    r.book.verdict(&p, &id, false, 62, end()).unwrap();
    assert_eq!(mark(&r, &c, Slot::SlowTier), pending);
    let (again, id) = offer(&r, &p, &c);
    assert_eq!(again, text);
    // A held verdict pays the shown mark, not a newer one at the same revision.
    r.sql(Main, "UPDATE main.known_states SET validity='stale'");
    let p = r
        .book
        .verdict(&p, &id, true, 63, end())
        .unwrap()
        .unwrap()
        .pin;
    assert_eq!(
        mark(&r, &c, Slot::SlowTier).as_deref(),
        Some("[1,1,0,0,0,null]")
    );
    assert_eq!(group_mark(&r, &c), None);
    stale_boundaries(&r, p, &c, Slot::SlowTier, "--slow", "[1,0,0,1,null,null]");
}

#[test]
#[ignore = "requires paired Node executables"]
fn malformed_observation_or_missing_witness_cannot_pay_a_recorded_match() {
    let (r, p, c) = recorded(RED);
    let plan = || Plan::Both(news(Event::Stop, None));
    // Even the same verified rows on ordinary History do not opt into 143.
    let lease = r.book.reserve(&p, end()).unwrap();
    r.observe(&c, Mode::History(&r.env), stopped(), plan(), |s| {
        let d = s.delta.unwrap();
        assert!(s.facts.unwrap().recorded.is_none());
        assert!(
            d.prepared
                .text
                .unwrap()
                .as_str()
                .unwrap()
                .contains("not run")
        );
    })
    .unwrap();
    r.book.release(lease).unwrap();
    let prior = group_mark(&r, &c);
    r.sql(Main, "UPDATE main.known_states SET observed_at=999");
    let lease = r.book.reserve(&p, end()).unwrap();
    assert!(
        r.observe(&c, Mode::RecordedStop(&r.env), stopped(), plan(), |_| ())
            .is_err()
    );
    r.book.release(lease).unwrap();
    assert_eq!(group_mark(&r, &c), prior);
    // A missing witness is no refusal: the result is unknown, not matched.
    r.sql(
        Main,
        "UPDATE main.known_states SET observed_at=0; DELETE FROM meta WHERE key LIKE 'dev.results.%'",
    );
    let lease = r.book.reserve(&p, end()).unwrap();
    r.observe(&c, Mode::RecordedStop(&r.env), stopped(), plan(), |s| {
        let text = s.delta.unwrap().prepared.text.unwrap();
        let text = text.as_str().unwrap();
        assert!(text.contains("1 failure (unknown)"), "{text}");
        assert!(text.contains("(excluding setup): 0 matched"), "{text}");
    })
    .unwrap();
    r.book.release(lease).unwrap();
    assert_eq!(group_mark(&r, &c), prior);
    // A genuinely stale result needs no witness and must not pay a match.
    r.sql(Main, "UPDATE main.known_states SET validity='stale'");
    let (text, id) = offer(&r, &p, &c);
    assert!(
        text.contains("Listed test files: 0 matched, 0 pending, 1 stale"),
        "{text}"
    );
    assert_eq!(text.matches("`squeal run suite --wait 60000`").count(), 1);
    r.book.verdict(&p, &id, true, 61, end()).unwrap().unwrap();
    assert_eq!(
        group_mark(&r, &c).as_deref(),
        Some(r#"[["suite","not run"]]"#)
    );
}
