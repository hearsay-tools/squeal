use super::*;
const L: StoreKind = StoreKind::Lint;
const KEY: &str = "lint-told:wt:s:main";
const STOP: Boundary = Boundary::Stop { ride: false };

fn fixture() -> Rig {
    let r = Rig::new();
    r.sql(L,r#"INSERT INTO meta VALUES ('lint-cursor:wt','{"revision":1,"environment":"env"}'),('lint-keying:wt','{"seq":1,"mode":"first","revision":1,"at":10,"transition":0}');"#);
    assert_eq!(
        r.job(L, seed_lint(r.me.clone(), 5000, "sq".into())),
        "Lint: 0 files with findings; sq lint lists them."
    );
    r
}
fn fail(r: &Rig, id: i64, tool: &str) {
    r.sql(L,format!(r#"INSERT INTO checks VALUES({id},'file{id}.js','{tool}');
    INSERT INTO states VALUES ('wt',{id},'fail','K','fail','F','blob',2,0,NULL,100);
    INSERT INTO results VALUES ({id},'K','fail','[{{"rule":"no-alert","message":"Bad."}}]','F','v',100,100);
    INSERT INTO transitions VALUES(NULL,'wt',{id},'pass-to-fail','[{{"rule":"no-alert","message":"Bad."}}]','[]',2,100);"#));
}
fn recover(r: &Rig) {
    r.sql(L,r#"UPDATE states SET outcome='pass',judged_key='P',judged_outcome='pass',judged_fingerprint=NULL;
    INSERT INTO transitions VALUES(NULL,'wt',1,'fail-to-pass','[]','[{"rule":"no-alert","message":"Bad."}]',3,110);"#);
}
fn read(r: &Rig) -> Lint {
    prepare_lint(&r.scratch, r.read()).unwrap()
}

#[test]
fn sixth_failure_is_required_even_when_only_counted() {
    let r = fixture();
    for i in 1..=5 {
        fail(&r, i, "eslint");
    }
    fail(&r, 6, "oxlint");
    let news = prepare_lint(
        &r.scratch,
        Read {
            boundary: STOP,
            ..r.read()
        },
    )
    .unwrap();
    let lines: Vec<_> = news
        .lines
        .iter()
        .map(|line| line.as_str().unwrap())
        .collect();
    assert_eq!(
        lines,
        [
            "FAIL lint: file1.js: 1 finding, +1 no-alert (Bad.)",
            "FAIL lint: file2.js: 1 finding, +1 no-alert (Bad.)",
            "FAIL lint: file3.js: 1 finding, +1 no-alert (Bad.)",
            "FAIL lint: file4.js: 1 finding, +1 no-alert (Bad.)",
            "FAIL lint: file5.js: 1 finding, +1 no-alert (Bad.)",
            "and 1 more lint change; my squeal lint --changed lists them.",
        ]
    );
    assert_eq!(news.untold.len(), 6);
    assert_eq!(news.findings_reason(2, |tool| (tool=="oxlint").then_some("final")),Some("Squeal policy checks puts the final group at stop and the final group ran at revision 2: 1 file has lint findings: file6.js (oxlint).".into()));
    assert_eq!(
        news.blocking_reason("sq", |tool| tool == "oxlint").unwrap(),
        "Squeal policy lint.blocking is on and 1 file went to fail lint since this session started: file6.js (1 finding). `sq lint --changed` lists them."
    );
    assert!(r.ack(news.patch));
    assert_eq!(
        snapshot(&r.scratch, L, |tx| tx.query_row(
            "SELECT told FROM views WHERE check_id=6",
            [],
            |row| row.get::<_, String>(0)
        ))
        .unwrap(),
        "count"
    );
    for _ in 0..2 {
        let next = read(&r);
        assert!(next.untold.is_empty() && next.lines.is_empty() && next.patch.is_none());
        assert_eq!(next.blocking.len(), 6);
    }
}

#[test]
fn edits_after_read_and_reverse_votes_leave_exact_evidence() {
    for newest in [true, false] {
        let r = fixture();
        fail(&r, 1, "eslint");
        let older = read(&r);
        assert_eq!(
            older.patch.as_ref().unwrap().prior_mark(),
            r.mark(L, KEY).unwrap()
        );
        fail(&r, 2, "eslint");
        let newer = read(&r);
        let (first, second) = if newest {
            (newer, older)
        } else {
            (older, newer)
        };
        assert!(r.ack(first.patch));
        let after = r.mark(L, KEY);
        assert!(!r.ack(second.patch));
        assert_eq!(r.mark(L, KEY), after);
        let next = read(&r);
        assert_eq!(next.untold.len(), usize::from(!newest));
        if !newest {
            assert_eq!(next.untold[0].path, "file2.js");
            assert!(r.ack(next.patch));
        }
        assert!(read(&r).lines.is_empty());
    }
    let r = fixture();
    fail(&r, 1, "eslint");
    let shown = read(&r);
    recover(&r);
    assert!(r.ack(shown.patch));
    let next = read(&r);
    assert_eq!(
        next.lines[0].as_str(),
        Some("PASS lint: file1.js: no findings")
    );
    assert!(r.ack(next.patch));
    assert!(read(&r).lines.is_empty());
}

#[test]
fn clean_keying_only_rides_at_stop_and_zero_to_zero_advances_silently() {
    let r = fixture();
    r.sql(L,r#"UPDATE meta SET value='{"seq":2,"mode":"config","revision":2,"at":20,"transition":0}' WHERE key='lint-keying:wt'"#);
    let stop = || {
        prepare_lint(
            &r.scratch,
            Read {
                boundary: STOP,
                ..r.read()
            },
        )
        .unwrap()
    };
    let zero = stop();
    assert!(zero.lines.is_empty());
    assert!(r.ack(zero.patch));
    assert!(stop().patch.is_none());
    fail(&r, 1, "eslint");
    assert!(r.ack(read(&r).patch));
    recover(&r);
    r.sql(L,r#"UPDATE meta SET value='{"seq":3,"mode":"config","revision":4,"at":30,"transition":2}' WHERE key='lint-keying:wt'"#);
    for _ in 0..2 {
        let silent = stop();
        assert!(silent.lines.is_empty() && silent.patch.is_none());
    }
    let next = read(&r);
    assert_eq!(next.side_notes, ["lint config changed"]);
    assert_eq!(
        next.lines[0].as_str(),
        Some("Lint config changed: 0 files with findings now; my squeal lint lists them.")
    );
    let riding = prepare_lint(
        &r.scratch,
        Read {
            boundary: Boundary::CommitOnlyStop,
            ..r.read()
        },
    )
    .unwrap();
    assert_eq!(next.lines, riding.lines);
    assert!(r.ack(riding.patch));
    assert!(read(&r).lines.is_empty());
}

#[test]
fn stale_failure_warns_but_never_blocks_and_stale_pass_is_deferred() {
    let r = fixture();
    fail(&r, 1, "oxlint");
    r.sql(L, "UPDATE states SET stale=1; DELETE FROM results;");
    let stale = read(&r);
    assert!(stale.blocking.is_empty());
    assert_eq!(
        stale.lines[0].as_str(),
        Some(
            "FAIL lint: file1.js (oxlint): findings not stored (an input changed since it was linted; linting resumes when the agent is idle), +1 no-alert (Bad.)"
        )
    );
    assert!(r.ack(stale.patch));
    recover(&r);
    let deferred = read(&r);
    assert!(deferred.lines.is_empty());
    assert!(r.ack(deferred.patch));
    assert!(
        r.mark(L, KEY)
            .unwrap()
            .contains(r#""deferred":[["file1.js",1,"oxlint"]]"#)
    );
    r.sql(L, "UPDATE states SET outcome='unknown'");
    assert!(read(&r).lines.is_empty());
    r.sql(L, "UPDATE states SET outcome='pass',stale=0");
    let pass = read(&r);
    assert_eq!(
        pass.lines[0].as_str(),
        Some("PASS lint: file1.js (oxlint): no findings")
    );
    assert!(r.ack(pass.patch));
    assert!(read(&r).lines.is_empty());
}

#[test]
fn replacement_drop_and_sibling_votes_are_independent() {
    let r = fixture();
    let mut sibling = r.me.clone();
    sibling.consumer.agent_id = "sub".into();
    r.job(L, seed_lint(sibling.clone(), 5000, "sq".into()));
    fail(&r, 1, "eslint");
    drop(read(&r));
    let old = read(&r);
    let other = prepare_lint(
        &r.scratch,
        Read {
            target: &sibling,
            ..r.read()
        },
    )
    .unwrap();
    assert_eq!(old.lines, other.lines);
    assert!(r.ack(other.patch));
    assert_eq!(read(&r).lines, old.lines);
    let mut successor = r.me.clone();
    successor.generation = Generation(format!("g{}", "3".repeat(32)));
    r.job(L, seed_lint(successor.clone(), 5000, "sq".into()));
    assert!(!r.ack(old.patch));
    assert!(!r.job(L, cleanup(Side::Lint, r.me.clone())));
    recover(&r);
    let after = prepare_lint(
        &r.scratch,
        Read {
            target: &successor,
            ..r.read()
        },
    )
    .unwrap();
    let other = prepare_lint(
        &r.scratch,
        Read {
            target: &sibling,
            ..r.read()
        },
    )
    .unwrap();
    assert_eq!(after.lines, other.lines);
    assert!(r.job(L, cleanup(Side::Lint, successor)));
    assert!(!r.ack(after.patch));
    assert!(r.ack(other.patch));
    assert_eq!(r.mark(L, KEY), None);
}

#[test]
fn exact_mark_view_and_generation_fence_changes_even_at_same_clock() {
    let r = fixture();
    fail(&r, 1, "eslint");
    let late = read(&r);
    r.sql(
        L,
        "UPDATE meta SET value=value||' ' WHERE key='lint-told:wt:s:main'",
    );
    assert!(!r.ack(late.patch));
    let retry = read(&r);
    assert_eq!(late.lines, retry.lines);
    assert!(r.ack(retry.patch));
    // Replace at the same instant, leaving identical TS marks and views.
    r.job(L, seed_lint(r.me.clone(), 5000, "sq".into()));
    r.sql(
        L,
        "INSERT INTO meta VALUES('lint-failures:wt','1'),('lint-failed:wt','bad config')",
    );
    let notice = read(&r);
    r.sql(L, "UPDATE views SET told_at=5001");
    assert!(!r.ack(notice.patch));
    r.sql(L, "UPDATE views SET told_at=5000");
    let prior = read(&r);
    let mut other = r.me.clone();
    other.generation = Generation(format!("g{}", "2".repeat(32)));
    r.sql(L, "DELETE FROM meta WHERE key LIKE 'lint-fail%'");
    r.job(L, seed_lint(other.clone(), 5000, "sq".into()));
    assert_eq!(
        prior.patch.as_ref().unwrap().prior_mark(),
        r.mark(L, KEY).unwrap()
    );
    assert!(!r.ack(prior.patch));
    assert!(prepare_lint(&r.scratch, r.read()).is_err());
    assert!(
        prepare_lint(
            &r.scratch,
            Read {
                target: &other,
                ..r.read()
            }
        )
        .unwrap()
        .lines
        .is_empty()
    );
}
