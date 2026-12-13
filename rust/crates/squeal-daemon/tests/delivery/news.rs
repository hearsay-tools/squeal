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
) -> Delta {
    let external = r.inputs(10, live);
    let roots = TempRoots::new::<&str>(&[]);
    let sides = sides();
    let display = display();
    let req = Request {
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
    let draft = r.read(|tx| delivery::read(tx, &req, &external, None, None, None));
    draft.finish(&r.scratch).unwrap()
}
fn report(r: &Rig, p: &Pin, c: &consumers::Pin, event: Event) -> (String, ReportId) {
    let lease = r.book.reserve(p, end()).unwrap();
    let d = history(r, c, Harness::ClaudeCode, event, false, true);
    assert!(d.prepared.vote && d.missing.is_empty());
    (
        d.prepared.text.unwrap().as_str().unwrap().into(),
        r.book.offer(lease, d.prepared.bundle).unwrap(),
    )
}
fn quiet(r: &Rig, p: &Pin, c: &consumers::Pin, event: Event) -> Pin {
    let lease = r.book.reserve(p, end()).unwrap();
    let d = history(r, c, Harness::ClaudeCode, event, false, true);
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
