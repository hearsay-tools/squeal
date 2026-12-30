use super::*;
use context::Event;
use delivery::{Delta, Request};
use squeal_hooks::{ReportId, news::TempRoots};

fn history(
    r: &Rig,
    c: &consumers::Pin,
    harness: Harness,
    event: Event,
    handed: bool,
    live: bool,
) -> std::io::Result<Delta> {
    let external = r.inputs(10, live);
    let roots = TempRoots::new::<&str>(&[]);
    let sides = sides();
    let display = display();
    let req = Request {
        writing: None,
        pin: c,
        harness,
        event,
        handed: handed.then_some(c.generation()),
        edited: !live,
        existing: None,
        at: 10,
        at_revision: None,
        display: &display,
        roots: &roots,
        sides: &sides,
    };
    let draft = snapshot(&r.scratch, M, |tx| {
        // Fixture has completed its scan and has no away ranges.
        let since = squeal_store::repos::registration(
            &squeal_store::Snapshot::borrowed(tx, M),
            c.key().identity(),
        )
        .unwrap();
        delivery::read(tx, &req, &external, None, None, since)
    })?;
    draft.finish(&r.scratch)
}
fn report(r: &Rig, p: &Pin, c: &consumers::Pin, event: Event) -> (String, ReportId) {
    let lease = r.book.reserve(p, end()).unwrap();
    let d = history(r, c, Harness::ClaudeCode, event, false, true).unwrap();
    assert!(d.prepared.vote && d.missing.is_empty());
    (
        d.prepared.text.unwrap().as_str().unwrap().into(),
        r.book.offer(lease, d.prepared.bundle).unwrap(),
    )
}
fn quiet(r: &Rig, p: &Pin, c: &consumers::Pin, event: Event) -> Pin {
    let lease = r.book.reserve(p, end()).unwrap();
    let d = history(r, c, Harness::ClaudeCode, event, false, true).unwrap();
    assert!(!d.prepared.vote && d.prepared.text.is_none() && d.missing.is_empty());
    r.book
        .silent(lease, d.prepared.bundle, 12, end(), move |tx| {
            d.guard.revalidate(tx)
        })
        .unwrap()
        .pin
}
const M: StoreKind = StoreKind::Main;
const PASS: &str = "INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','case',0,1); INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES('@wt',1,'pass','current')";
const FAIL: &str = "UPDATE known_states SET outcome='fail',fingerprint='A',summary='broken A'";
const RECOVER: &str = "UPDATE known_states SET outcome='pass',fingerprint=NULL,summary=NULL";
#[test]
fn reverse_votes_keep_siblings_and_a_held_change_leaves_recovery_owed() {
    let r = Rig::new();
    r.sql(M, PASS);
    let h = Harness::ClaudeCode;
    let (a, c) = r.start("a", h, "startup");
    let (b, d) = r.start("b", h, "startup");
    r.header(&a, &c, h, true);
    r.header(&b, &d, h, true);
    let a = quiet(&r, &a, &c, Event::Tool);
    let b = quiet(&r, &b, &d, Event::Tool);
    r.sql(M, FAIL);
    let (text, lost) = report(&r, &a, &c, Event::Peek);
    assert!(
        text.contains("PASS -> FAIL") && text.contains("stale") && text.contains("my sq why"),
        "{text}"
    );
    r.book.verdict(&a, &lost, false, 11, end()).unwrap();
    let (retry, yes) = report(&r, &a, &c, Event::Peek);
    assert_eq!(text, retry);
    let (_, no) = report(&r, &b, &d, Event::Tool);
    r.book.verdict(&b, &no, false, 11, end()).unwrap();
    r.book.verdict(&a, &yes, true, 11, end()).unwrap();
    quiet(&r, &a, &c, Event::Tool);
    r.sql(
        M,
        "UPDATE known_states SET fingerprint='B',summary='broken B'",
    );
    let (text, id) = report(&r, &a, &c, Event::Tool);
    assert!(
        text.contains("broken B") && text.contains("FAIL -> FAIL"),
        "{text}"
    );
    r.sql(M, RECOVER);
    r.book.verdict(&a, &id, true, 12, end()).unwrap();
    quiet(&r, &a, &c, Event::Peek);
    let (text, id) = report(&r, &a, &c, Event::Stop);
    assert!(
        text.contains("FAIL -> PASS")
            && text.contains("stale")
            && !text.contains("Known failures: 0"),
        "{text}"
    );
    r.book.verdict(&a, &id, true, 13, end()).unwrap();
    quiet(&r, &a, &c, Event::Tool);
    quiet(&r, &b, &d, Event::Tool);
    r.writers.close().unwrap();
}

#[test]
fn handed_pi_suppresses_only_its_own_generation_and_even_silence_needs_a_vote() {
    let r = Rig::new();
    let h = Harness::Pi;
    let (p, c) = r.start("a", h, "startup");
    let (_, other) = r.start("b", h, "startup");
    r.header(&p, &c, h, false);
    r.read(|tx| {
        assert!(delivery::debt(tx, &c, h, Some(other.generation())).is_err());
        assert!(delivery::debt(tx, &c, Harness::ClaudeCode, Some(c.generation())).is_err());
        Ok(())
    });
    for yes in [false, true] {
        assert!(history(&r, &c, h, Event::Prompt, false, true).is_err());
        let lease = r.book.reserve(&p, end()).unwrap();
        let d = history(&r, &c, h, Event::Prompt, true, true)
            .unwrap()
            .prepared;
        assert!(d.text.is_none() && d.vote && d.pi.is_none());
        let id = r.book.offer(lease, d.bundle).unwrap();
        assert_eq!(
            r.book.verdict(&p, &id, yes, 11, end()).unwrap().is_some(),
            yes
        );
        assert_eq!(r.read(|tx| Ok(context::owed(tx, &c)?.is_some())), !yes);
    }
    let clear = history(&r, &c, h, Event::Tool, true, true)
        .unwrap()
        .prepared;
    assert!(!clear.vote && clear.pi == Some(PiRegistration::Cleared));
    r.writers.close().unwrap();
}
const RECOUNT: &str = r#"INSERT INTO meta VALUES('recount:@wt','{"threshold":22,"revision":2,"at":7,"reason":"threshold"}')"#;
const LINT: &str =
    "INSERT INTO meta VALUES('lint-failed:@wt','config failed'),('lint-failures:@wt','1')";
#[test]
fn stop_holds_code_until_lint_and_a_lost_mixed_report_is_owed_in_order() {
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    r.sql(M, PASS);
    let (p, c) = r.start("a", h, "startup");
    r.header(&p, &c, h, true);
    r.sql(StoreKind::Code, RECOUNT);
    let p = quiet(&r, &p, &c, Event::Stop);
    r.sql(StoreKind::Lint, LINT);
    let (text, id) = report(&r, &p, &c, Event::Stop);
    assert!(
        text.starts_with("SQUEAL · complexity threshold changed; lint unknown")
            && text.contains("Complexity threshold is now 22")
            && text.contains("config failed"),
        "{text}"
    );
    r.book.verdict(&p, &id, false, 10, end()).unwrap();
    r.sql(M, FAIL);
    let lease = r.book.reserve(&p, end()).unwrap();
    let d = history(&r, &c, h, Event::Tool, false, false).unwrap();
    let text = d.prepared.text.unwrap();
    let text = text.as_str().unwrap();
    let mut rest = text;
    for part in [
        "PASS -> FAIL",
        "Full output: my sq why",
        "Complexity threshold is now 22",
        "config failed",
        "Not validated",
    ] {
        rest = rest
            .split_once(part)
            .unwrap_or_else(|| panic!("missing {part}: {text}"))
            .1;
    }
    let id = r.book.offer(lease, d.prepared.bundle).unwrap();
    let ok = r.book.verdict(&p, &id, true, 11, end()).unwrap().unwrap();
    assert!(matches!(ok.code, Some(Ok(true))) && matches!(ok.lint, Some(Ok(true))));
    let again = history(&r, &c, h, Event::Tool, false, false).unwrap();
    assert!(
        !again
            .prepared
            .text
            .is_some_and(|t| t.as_str().unwrap().contains("config failed"))
    );
    r.writers.close().unwrap();
}
#[test]
fn broken_lint_is_not_silence_and_cannot_consume_the_test_report() {
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    r.sql(M, PASS);
    let (p, c) = r.start("a", h, "startup");
    r.header(&p, &c, h, true);
    r.sql(
        StoreKind::Lint,
        "UPDATE meta SET value='broken' WHERE key='lint-told:@wt:a:main'",
    );
    assert!(history(&r, &c, h, Event::Tool, false, true).is_err());
    r.sql(M, FAIL);
    let d = history(&r, &c, h, Event::Tool, false, true).unwrap();
    assert!(matches!(
        d.missing.as_slice(),
        [(squeal_daemon::surfaces::Side::Lint, _)]
    ));
    assert!(
        d.prepared
            .text
            .unwrap()
            .as_str()
            .unwrap()
            .contains("PASS -> FAIL")
    );
    r.writers.close().unwrap();
}

#[test]
fn commit_only_stop_names_the_commit_but_does_not_spend_code() {
    let r = Rig::new();
    fs::write(r.env.root().join("squeal.config.json"),r#"{"checks":[{"name":"browser","runner":"vitest","tests":["test/browser/**"],"at":"manual"}]}"#).unwrap();
    let h = Harness::ClaudeCode;
    let (p, c) = r.start("a", h, "startup");
    r.header(&p, &c, h, true);
    r.sql(StoreKind::Code, RECOUNT);
    r.sql(M,r#"INSERT INTO meta VALUES('commit-reports:@wt','{"seen":"abcdef012","reports":[{"commit":"abcdef012","revision":1,"at":8,"failed":"unknown"}]}')"#);
    let (text, id) = report(&r, &p, &c, Event::Stop);
    assert!(
        text.contains("commit abcdef0")
            && text.contains("Commit abcdef0")
            && !text.contains("Complexity"),
        "{text}"
    );
    let p = r
        .book
        .verdict(&p, &id, true, 11, end())
        .unwrap()
        .unwrap()
        .pin;
    let p = quiet(&r, &p, &c, Event::Stop);
    let (text, id) = report(&r, &p, &c, Event::Tool);
    assert!(
        text.contains("Complexity threshold is now 22") && !text.contains("Commit abcdef0"),
        "{text}"
    );
    r.book.verdict(&p, &id, true, 12, end()).unwrap();
    r.writers.close().unwrap();
}

#[test]
fn a_changed_prior_told_slot_invalidates_the_bundle_not_the_next_delivery() {
    let r = Rig::new();
    let h = Harness::ClaudeCode;
    r.sql(M, PASS);
    let (p, c) = r.start("a", h, "startup");
    r.header(&p, &c, h, true);
    let p = quiet(&r, &p, &c, Event::Tool);
    r.sql(M, FAIL);
    let (_, id) = report(&r, &p, &c, Event::Tool);
    let consumer = c.clone();
    r.write(move |tx| {
        let patch = consumer.patch(tx, consumers::Change::Commit("different".into()))?;
        assert!(consumers::apply(tx, &[patch])?);
        Ok(())
    });
    assert!(r.book.verdict(&p, &id, true, 11, end()).is_err());
    let d = history(&r, &c, h, Event::Tool, false, true).unwrap();
    assert!(
        d.prepared
            .text
            .unwrap()
            .as_str()
            .unwrap()
            .contains("PASS -> FAIL")
    );
    r.writers.close().unwrap();
}
