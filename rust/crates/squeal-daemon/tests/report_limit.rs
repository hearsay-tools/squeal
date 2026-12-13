//! 032-124: an exact fit is not evidence that a remedy was cut.
include!("delivery/rig.rs");

use context::Event;
use squeal_hooks::news::TempRoots;
use squeal_json::JsString as J;
const MAIN: StoreKind = StoreKind::Main;
const H: Harness = Harness::ClaudeCode;

fn history(
    r: &Rig,
    c: &consumers::Pin,
    event: Event,
    cmd: &J,
    edited: bool,
) -> std::io::Result<delivery::Delta> {
    let external = r.inputs(10, !edited);
    let req = delivery::Request {
        pin: c,
        harness: H,
        event,
        handed: None,
        edited,
        existing: None,
        at: 10,
        at_revision: None,
        display: &Display {
            command: cmd,
            zone: &UTC,
        },
        roots: &TempRoots::new::<&str>(&[]),
        sides: &sides(),
    };
    let draft = snapshot(&r.scratch, MAIN, |tx| {
        let since = squeal_store::repos::registration(
            &squeal_store::Snapshot::borrowed(tx, MAIN),
            c.key().identity(),
        )
        .unwrap();
        delivery::read(tx, &req, &external, None, None, since)
    })?;
    draft.finish(&r.scratch)
}

fn pass(r: &Rig, n: usize) {
    r.sql(MAIN,&format!("WITH RECURSIVE seq(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM seq WHERE i<{n})
    INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
    SELECT i,'test','app','x',printf('case %02d %s',i,'{}'),0,1 FROM seq;
    INSERT INTO known_states(worktree_id,check_id,outcome,validity) SELECT '@wt',id,'pass','current' FROM checks;", "n".repeat(60)));
}
fn fail(r: &Rig) {
    r.sql(MAIN,&format!("UPDATE known_states SET outcome='fail',observed_at=1,fingerprint='A'||check_id,summary=printf('%02d 💡%s',check_id,'{}')", "x".repeat(295)));
}
fn mixed(r: &Rig, why: &str) {
    r.sql(StoreKind::Code,r#"INSERT INTO meta VALUES('recount:@wt','{"threshold":22,"revision":2,"at":7,"reason":"threshold"}')"#);
    r.sql(
        StoreKind::Lint,
        &format!("INSERT INTO meta VALUES('lint-failed:@wt','{why}'),('lint-failures:@wt','1')"),
    );
}

fn failures(r: &Rig, n: usize, pad: usize) -> (Pin, consumers::Pin) {
    pass(r, n);
    let (p, c) = r.start("a", H, "resume");
    r.header(&p, &c, H, true);
    fail(r);
    mixed(r, &format!("lint 💡{}", "a".repeat(pad)));
    (p, c)
}

fn views(r: &Rig) -> i64 {
    r.read(|tx| {
        tx.query_row(
            "SELECT count(*) FROM consumer_views WHERE outcome='fail'",
            [],
            |row| row.get(0),
        )
    })
}

#[test]
fn exact_mixed_report_keeps_all_three_effects_until_vote() {
    let r = Rig::new();
    let (p, c) = failures(&r, 21, 42);
    let mut previous = None;
    for yes in [false, true] {
        let lease = r.book.reserve(&p, end()).unwrap();
        let d = history(&r, &c, Event::Tool, display().command, false).unwrap();
        assert!(d.prepared.vote && d.missing.is_empty());
        let text = d.prepared.text.unwrap();
        assert_eq!(text.len_utf16(), 10000);
        let t = text.as_str().unwrap();
        assert_eq!(t.matches("PASS -> FAIL").count(), 21);
        assert!(t.contains("Full output: my sq why '[app] x > case 01"));
        assert!(t.contains("my sq code lists them.\n\nLint: unknown: lint 💡"));
        if let Some(first) = previous {
            assert_eq!(first, text);
        }
        previous = Some(text);
        let id = r.book.offer(lease, d.prepared.bundle).unwrap();
        assert_eq!(views(&r), 0);
        let settled = r.book.verdict(&p, &id, yes, 11, end()).unwrap();
        if yes {
            let paid = settled.unwrap();
            assert_eq!(paid.code, Some(Ok(true)));
            assert_eq!(paid.lint, Some(Ok(true)));
            assert_eq!(views(&r), 21);
            let lease = r.book.reserve(&paid.pin, end()).unwrap();
            let next = history(&r, &c, Event::Tool, display().command, false).unwrap();
            assert!(!next.prepared.vote && next.prepared.text.is_none());
            r.book.release(lease).unwrap();
        } else {
            assert!(settled.is_none());
        }
    }
    r.writers.close().unwrap();
}

#[test]
fn stop_appends_known_lines_after_pricing_the_delta() {
    let r = Rig::new();
    let (p, c) = failures(&r, 21, 41);
    let lease = r.book.reserve(&p, end()).unwrap();
    let text = history(&r, &c, Event::Stop, display().command, false)
        .unwrap()
        .prepared
        .text
        .unwrap();
    assert_eq!(text.len_utf16(), 10095);
    assert!(text.as_str().unwrap().ends_with(
        "Earlier failures: 0 pending rerun, 21 stale (not counted until a rerun fails)"
    ));
    r.book.release(lease).unwrap();
    r.writers.close().unwrap();
}

#[test]
fn clipped_status_cannot_be_charged_even_with_an_edit_warning() {
    let r = Rig::new();
    let (p, c) = failures(&r, 40, 0);
    for edited in [false, true] {
        let lease = r.book.reserve(&p, end()).unwrap();
        assert!(history(&r, &c, Event::Tool, &"c".repeat(700).into(), edited).is_err());
        r.book.release(lease).unwrap();
        assert_eq!(views(&r), 0);
    }
    let lease = r.book.reserve(&p, end()).unwrap();
    let d = history(&r, &c, Event::Tool, display().command, false).unwrap();
    let text = d.prepared.text.unwrap();
    let t = text.as_str().unwrap();
    assert_eq!(t.matches("PASS -> FAIL").count(), 20);
    assert!(t.contains("Not shown: 20 more changed checks (20 FAIL: 20 tests). `my sq status` lists every known failure."));
    assert!(t.contains("Full output: my sq why"));
    let id = r.book.offer(lease, d.prepared.bundle).unwrap();
    let paid = r.book.verdict(&p, &id, true, 11, end()).unwrap().unwrap();
    assert_eq!(paid.code, Some(Ok(true)));
    assert_eq!(paid.lint, Some(Ok(true)));
    assert_eq!(views(&r), 40);
    r.writers.close().unwrap();
}
