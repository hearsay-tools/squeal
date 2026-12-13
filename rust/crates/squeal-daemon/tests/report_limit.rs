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
    let name = "n".repeat(60);
    r.sql(
        MAIN,
        &format!(
            "WITH RECURSIVE seq(i) AS (SELECT 1 UNION ALL SELECT i+1 FROM seq WHERE i<{n})
         INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
         SELECT i,'test','app','x',printf('case %02d %s',i,'{name}'),0,1 FROM seq;
         INSERT INTO known_states(worktree_id,check_id,outcome,validity)
         SELECT '@wt',id,'pass','current' FROM checks;"
        ),
    );
}

fn fail(r: &Rig) {
    // Distinct groups, each with a 300-unit summary including an astral character.
    let summary = "x".repeat(295);
    r.sql(
        MAIN,
        &format!(
            "UPDATE known_states SET outcome='fail',observed_at=1,fingerprint='A'||check_id,
         summary=printf('%02d 💡%s',check_id,'{summary}')"
        ),
    );
}

fn mixed(r: &Rig, why: &str) {
    r.sql(
        StoreKind::Code,
        r#"INSERT INTO meta VALUES('recount:@wt',
        '{"threshold":22,"revision":2,"at":7,"reason":"threshold"}')"#,
    );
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
        assert_eq!(text.len_utf16(), 10_000);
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
    assert_eq!(text.len_utf16(), 10_095);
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

#[path = "report_limit/registration.rs"]
mod registration;
#[path = "report_limit/typescript.rs"]
mod typescript;

fn ordinary() -> [J; 2] {
    use squeal_daemon::test_news;
    use squeal_hooks::news;
    let r = Rig::new();
    pass(&r, 21);
    r.sql(
        MAIN,
        &format!(
            "UPDATE checks SET full_name=full_name||'{}' WHERE id=21",
            "n".repeat(141)
        ),
    );
    let (p, c) = r.start("a", H, "resume");
    r.header(&p, &c, H, true);
    fail(&r);
    let lease = r.book.reserve(&p, end()).unwrap();
    let ext = r.inputs(10, true);
    let (input, status) = r.read(|tx| {
        Ok((
            test_news::read(tx, &c, 10, None)?,
            ext.status(tx, &c, None)?,
        ))
    });
    let roots = TempRoots::new::<&str>(&[]);
    let plan = news::plan(&input.snapshot(&roots), None);
    let raw = |cmd: &J| {
        let d = Display {
            command: cmd,
            zone: &UTC,
        };
        let parts = status.header.parts(&d, Some(Default::default())).unwrap();
        let ctx = news::Context {
            header: parts.line.into_iter().collect(),
            ..Default::default()
        };
        let text = news::render(&plan, cmd, news::MESSAGE_CAP, &ctx).unwrap();
        assert_eq!(text.len_utf16(), 10_000);
        text
    };
    let long = "c".repeat(700).into();
    let cut = raw(&long);
    assert!(cut.as_str().unwrap().contains("ccc...\n\nFull output:"));
    assert!(history(&r, &c, Event::Tool, &long, false).is_err());
    assert_eq!(views(&r), 0);
    // Only Stop admits the same TS preview (ordinaryCut in the oracle).
    // Neither the preview nor its appended status is evidence of a vote.
    let stop = history(&r, &c, Event::Stop, &long, false).unwrap();
    assert!(stop.prepared.vote);
    let text = stop.prepared.text.unwrap();
    assert!(text.as_str().unwrap().starts_with(cut.as_str().unwrap()));
    assert!(text.as_str().unwrap().ends_with(
        "\nEarlier failures: 0 pending rerun, 21 stale (not counted until a rerun fails)"
    ));
    assert_eq!(views(&r), 0);
    let intact = raw(display().command);
    let d = history(&r, &c, Event::Tool, display().command, false).unwrap();
    assert_eq!(d.prepared.text.as_ref(), Some(&intact));
    assert_eq!(intact.as_str().unwrap().matches("PASS -> FAIL").count(), 21);
    r.book.release(lease).unwrap();
    r.writers.close().unwrap();
    [intact, cut]
}

#[test]
fn ordinary_failures_and_a_cut_remedy_can_both_fill_the_budget() {
    ordinary();
}
