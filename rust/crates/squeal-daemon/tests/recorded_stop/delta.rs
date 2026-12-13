use super::*;

#[path = "marks.rs"]
mod marks;
use StoreKind::{Code, Lint, Main};
use consumers::{Change, Slot};
use squeal_hooks::ReportId;

fn mixed(r: &Rig) {
    r.sql(Code, r#"INSERT INTO meta VALUES('recount:@wt','{"threshold":22,"revision":1,"at":7,"reason":"threshold"}')"#);
    r.sql(
        Lint,
        "INSERT INTO meta VALUES('lint-failed:@wt','config failed 💡'),('lint-failures:@wt','1')",
    );
}

fn mark(r: &Rig, c: &consumers::Pin, slot: Slot) -> Option<String> {
    r.read(|tx| {
        Ok(c.read(tx, slot)?
            .stored()
            .and_then(|v| v.as_str())
            .map(str::to_owned))
    })
}

fn group_mark(r: &Rig, c: &consumers::Pin) -> Option<String> {
    mark(r, c, Slot::Groups)
}

fn offer(r: &Rig, p: &Pin, c: &consumers::Pin) -> (String, ReportId) {
    let lease = r.book.reserve(p, end()).unwrap();
    let prepared = r
        .observe(
            c,
            Mode::RecordedStop(&r.env),
            stopped(),
            Plan::Both(news(Event::Stop, None)),
            |s| {
                let d = s.delta.unwrap();
                assert!(d.prepared.vote && d.missing.is_empty());
                d.prepared
            },
        )
        .unwrap();
    let text = prepared.text.unwrap().as_str().unwrap().to_owned();
    (text, r.book.offer(lease, prepared.bundle).unwrap())
}

fn quiet(r: &Rig, p: &Pin, c: &consumers::Pin) -> Pin {
    let lease = r.book.reserve(p, end()).unwrap();
    let (b, g) = r
        .observe(
            c,
            Mode::RecordedStop(&r.env),
            stopped(),
            Plan::Both(news(Event::Stop, None)),
            |s| {
                let d = s.delta.unwrap();
                assert!(
                    d.missing.is_empty() && !d.prepared.vote && d.prepared.text.is_none(),
                    "{:?}",
                    d.prepared.text
                );
                (d.prepared.bundle, s.guard)
            },
        )
        .unwrap();
    r.book
        .silent(lease, b, 65, end(), move |tx| g.revalidate(tx))
        .unwrap()
        .pin
}

#[test]
#[ignore = "requires paired Node executables"]
fn mixed_classes_keep_raw_stop_presence_without_promoting_history() {
    let (r, p, c) = recorded(&format!(
        "{RED} test('second',()=>{{throw Error('other')}}); test('third',()=>{{throw Error('last')}});"
    ));
    let pin = c.clone();
    assert!(r.write(move |tx| consumers::apply(
        tx,
        &[pin.patch(
            tx,
            Change::Liveness(squeal_json::object! {"startingSince"=>40})
        )?]
    )));
    r.sql(
        Main,
        "UPDATE known_states SET validity='pending',pending_phase='running'
         WHERE check_id IN (SELECT id FROM checks WHERE full_name='red');
         UPDATE known_states SET validity='stale'
         WHERE check_id IN (SELECT id FROM checks WHERE full_name='second')",
    );
    let (text, id) = offer(&r, &p, &c);
    assert!(
        text.contains("stopped by request")
            && text.contains("`squeal start`")
            && !text.contains("daemon is starting"),
        "{text}"
    );
    assert!(text.contains(concat!(
        "Recorded failures: 1 failure (matched): [app] x.test.mjs > third (failed at revision 0); ",
        "1 failure (pending): [app] x.test.mjs > red (failed at revision 0); ",
        "1 failure (stale): [app] x.test.mjs > second (failed at revision 0)."
    )), "{text}");
    assert!(text.contains("Checks (excluding setup): 2 matched, 1 pending, 1 stale, 0 unknown."));
    assert!(!text.contains("current") && !text.contains("not run at revision"));
    r.book.verdict(&p, &id, false, 61, end()).unwrap();
}

#[test]
#[ignore = "requires paired Node executables"]
fn changed_group_and_side_only_news_share_the_same_recorded_cut() {
    let (r, p, c) = recorded(RED);
    r.sql(Main, "UPDATE test_file_keys SET pending='queued'");
    let (text, id) = offer(&r, &p, &c);
    assert!(
        text.contains("Checks (excluding setup): 2 matched")
            && text.contains("Listed test files: 0 matched, 1 pending"),
        "{text}"
    );
    let p = r
        .book
        .verdict(&p, &id, true, 61, end())
        .unwrap()
        .unwrap()
        .pin;
    let queued = group_mark(&r, &c);
    assert_eq!(queued.as_deref(), Some(r#"[["suite","waiting"]]"#));
    r.sql(Main, "UPDATE test_file_keys SET pending=NULL");
    let path = r.env.root().join("squeal.config.json");
    let policy = fs::read_to_string(&path).unwrap();
    fs::write(
        path,
        policy.replacen(
            '{',
            r#"{"lint":{"enabled":true},"complexity":{"enabled":true},"#,
            1,
        ),
    )
    .unwrap();
    mixed(&r);
    let (text, id) = offer(&r, &p, &c);
    assert!(
        text.starts_with("SQUEAL · complexity threshold changed; lint unknown"),
        "{text}"
    );
    assert!(!text.contains("FAIL  ") && !text.contains("not run") && !text.contains("current"));
    assert!(
        text.contains("1 failure (matched)")
            && text.contains("Listed test files: 1 matched")
            && text.contains("suite: 1 test file listed; 0 pending"),
        "{text}"
    );
    assert_eq!(text.matches("`squeal run suite --wait 60000`").count(), 1);
    assert!(r.book.verdict(&p, &id, false, 62, end()).unwrap().is_none());
    assert_eq!(group_mark(&r, &c), queued);
    let (retry, id) = offer(&r, &p, &c);
    assert_eq!(retry, text);
    let paid = r.book.verdict(&p, &id, true, 63, end()).unwrap().unwrap();
    assert_eq!((paid.code, paid.lint), (Some(Ok(true)), Some(Ok(true))));
    assert_eq!(
        group_mark(&r, &c).as_deref(),
        Some(r#"[["suite","current"]]"#)
    );
    let p = quiet(&r, &paid.pin, &c);
    let p = quiet(&r, &p, &c);
    marks::stale_boundaries(&r, p, &c, Slot::Groups, "suite", r#"[["suite","not run"]]"#);
}

fn stale_failure() -> (Rig, Pin, consumers::Pin) {
    let r = Rig::new();
    fs::write(
        r.env.root().join("squeal.config.json"),
        r#"{"lint":{"enabled":true},"complexity":{"enabled":true}}"#,
    )
    .unwrap();
    r.sql(
        Main,
        "INSERT INTO revisions VALUES('@wt',1,5,NULL,0,'watch','[]');
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
        VALUES(1,'test','app','x','case',0,1);
        INSERT INTO test_file_keys VALUES('@wt','app','x',NULL,1,NULL);
        INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at)
        VALUES('@wt',1,'pass','stale',1)",
    );
    let (p, c) = r.start("s", Harness::Codex, "startup");
    r.header(&p, &c, Harness::Codex, true);
    r.sql(
        Main,
        "UPDATE known_states SET outcome='fail',fingerprint='A',summary='broken 💡'",
    );
    mixed(&r);
    (r, p, c)
}

#[test]
fn a_missed_prior_pays_nothing_and_a_recovery_during_output_is_still_owed() {
    let (r, p, c) = stale_failure();
    let (text, id) = offer(&r, &p, &c);
    let mut rest = text.as_str();
    for part in [
        "PASS -> FAIL",
        "broken 💡",
        "Full output: squeal why",
        "Complexity threshold is now 22",
        "config failed 💡",
        "Recorded at revision 1; workspace not verified.",
        "1 failure (stale)",
        "`squeal status` shows details.",
    ] {
        rest = rest
            .split_once(part)
            .unwrap_or_else(|| panic!("missing {part}: {text}"))
            .1;
    }
    let pin = c.clone();
    assert!(
        r.write(move |tx| consumers::apply(tx, &[pin.patch(tx, Change::Groups("[]".into()))?]))
    );
    assert!(matches!(
        r.book.verdict(&p, &id, true, 61, end()),
        Err(Error::Stale)
    ));
    let (retry, id) = offer(&r, &p, &c);
    assert_eq!(retry, text);
    r.sql(
        Main,
        "UPDATE known_states SET outcome='pass',fingerprint=NULL,summary=NULL",
    );
    let paid = r.book.verdict(&p, &id, true, 62, end()).unwrap().unwrap();
    assert_eq!((paid.code, paid.lint), (Some(Ok(true)), Some(Ok(true))));
    let (next, id) = offer(&r, &paid.pin, &c);
    assert!(
        next.contains("FAIL -> PASS") && next.contains("Recorded failures: 0."),
        "{next}"
    );
    assert!(!next.contains("config failed") && !next.contains("Complexity threshold"));
    let p = r
        .book
        .verdict(&paid.pin, &id, true, 63, end())
        .unwrap()
        .unwrap()
        .pin;
    quiet(&r, &p, &c);
}

#[test]
fn an_oversized_recorded_tail_refuses_the_whole_draft_before_offer() {
    let (r, p, c) = stale_failure();
    r.sql(Main, r#"INSERT INTO meta VALUES('awaiting-install.@wt','["pkg"]'),('install-command.@wt','install 💡')"#);
    let (text, id) = offer(&r, &p, &c);
    r.book.verdict(&p, &id, false, 61, end()).unwrap();
    let tail = r.facts(&c, stopped(), |s| {
        let recorded = s.facts.as_ref().unwrap().recorded.as_ref().unwrap();
        let lines =
            squeal_daemon::stop_text::recorded_lines(recorded, &s.status, s.display).unwrap();
        squeal_text::js::join(&lines, "\n")
    });
    assert!(text.ends_with(tail.as_str().unwrap()));
    assert!(text.contains("Awaiting dependency installation in pkg (`install 💡`)"));
    let extra = squeal_hooks::news::MESSAGE_CAP - tail.len_utf16();
    let pad = "x".repeat(extra);
    r.sql(
        Main,
        &format!("UPDATE meta SET value='install 💡{pad}x' WHERE key='install-command.@wt'"),
    );
    let lease = r.book.reserve(&p, end()).unwrap();
    assert!(
        r.observe(
            &c,
            Mode::RecordedStop(&r.env),
            stopped(),
            Plan::Both(news(Event::Stop, None)),
            |_| ()
        )
        .is_err()
    );
    r.book.release(lease).unwrap();
    r.sql(
        Main,
        &format!("UPDATE meta SET value='install 💡{pad}' WHERE key='install-command.@wt'"),
    );
    let (fit, id) = offer(&r, &p, &c);
    assert_eq!(fit, text.replace("install 💡", &format!("install 💡{pad}")));
    r.book.verdict(&p, &id, false, 62, end()).unwrap();
}
