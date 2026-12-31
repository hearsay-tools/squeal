use super::*;
const C: StoreKind = StoreKind::Code;
const POLICY: Complexity = Complexity {
    threshold: 20,
    max_file_bytes: 524288,
};
const STOP: Boundary = Boundary::Stop { ride: false };
const FAIL: &str =
    "FAIL complexity: selectTier (src/core/scheduler/tiers.ts:120) is 23, over 20 (ESLint rule)";
fn counted() -> Rig {
    let r = Rig::new();
    r.sql(C,r#"INSERT INTO meta VALUES('pass:wt','{"revision":1}');
        INSERT INTO checks VALUES(1,'src/core/scheduler/tiers.ts','selectTier',0);
        INSERT INTO files VALUES('wt','src/core/scheduler/tiers.ts','a','typescript',1,128,1,0);
        INSERT INTO counts VALUES('a','typescript',1,'[{"qualifiedName":"selectTier","occurrence":0,"range":{"startLine":120},"complexity":23}]','[]',1);
        INSERT INTO states VALUES('wt',1,'complexity','pass',18,20,10,'a',1,NULL,NULL);"#);
    r
}
fn seed(r: &Rig) -> String {
    r.job(C, seed_code(r.me.clone(), 50, POLICY, vec![]))
        .render("sq")
}
fn over(r: &Rig, revision: i64) {
    r.sql(C,format!("UPDATE states SET outcome='fail',value=23,edited_revision={revision},edited_at=100;
        INSERT INTO transitions VALUES(NULL,'wt',1,'complexity','pass-to-fail','pass','fail',18,23,20,{revision},100);"));
}
fn read(r: &Rig) -> Code {
    prepare_code(&r.scratch, r.read(), POLICY, Alongside::default()).unwrap()
}

#[test]
fn a_registration_counts_only_files_with_a_count_of_their_own_kind() {
    let r = counted();
    // No count, then a count of the same text by another version of the counter,
    // then a file that is too big to count.
    r.sql(
        C,
        "INSERT INTO files VALUES('wt','b.ts','b','typescript',1,1,1,0),
            ('wt','c.ts','a','typescript',2,1,1,0),('wt','d.ts','d','typescript',1,1,1,1),
            ('other','e.ts','e','typescript',1,1,1,0);",
    );
    assert_eq!(seed(&r), "Complexity: counting, 1 of 3 files.");
}

#[test]
fn lone_code_waits_at_stop_but_a_new_crossing_can_block() {
    let r = counted();
    assert_eq!(
        seed(&r),
        "Complexity: 0 functions over 20; sq code lists them."
    );
    over(&r, 2);
    for boundary in [STOP, Boundary::CommitOnlyStop] {
        let stop = prepare_code(
            &r.scratch,
            Read {
                boundary,
                blocking: false,
                ..r.read()
            },
            POLICY,
            Alongside::default(),
        )
        .unwrap();
        assert!(stop.patch.is_none() && stop.lines.is_empty() && stop.blocking.is_none());
    }
    let held = prepare_code(
        &r.scratch,
        Read {
            boundary: STOP,
            ..r.read()
        },
        POLICY,
        Alongside::default(),
    )
    .unwrap();
    assert_eq!(
        held.blocking.unwrap(),
        "Squeal policy complexity.blocking is on and 1 function went over the complexity threshold 20 since this session started: selectTier (src/core/scheduler/tiers.ts:120). `my squeal code --changed` lists them."
    );
    let carried = prepare_code(
        &r.scratch,
        Read {
            boundary: STOP,
            ..r.read()
        },
        POLICY,
        Alongside {
            lint_news: true,
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(carried.lines, [FAIL]);
    drop(carried);
    let tool = read(&r);
    assert_eq!(tool.lines, [FAIL]);
    assert!(r.ack(tool.patch));
    assert!(read(&r).lines.is_empty());
    assert!(read(&r).blocking.is_some());
}

#[test]
fn preexisting_and_changed_threshold_seed_by_count() {
    let r = counted();
    over(&r, 1);
    assert_eq!(
        seed(&r),
        "Complexity: 1 function over 20; sq code lists them."
    );
    let prior = read(&r);
    assert!(prior.lines.is_empty() && prior.blocking.is_none());
    r.sql(C,r#"UPDATE states SET threshold=22;
        INSERT INTO meta VALUES ('recount:wt','{"threshold":22,"revision":2,"at":6000,"reason":"threshold"}');"#);
    let first = read(&r);
    assert_eq!(
        first.lines,
        ["Complexity threshold is now 22: 1 function over; my squeal code lists them."]
    );
    assert_eq!(first.side_notes, ["complexity threshold changed"]);
    assert!(first.blocking.is_none());
    assert!(r.ack(first.patch));
    assert_eq!(r.mark(C, "seeded:wt:s:main").as_deref(), Some("6000"));
    assert!(read(&r).lines.is_empty());
}

#[test]
fn grouped_measures_follow_ts_order_and_block_once_per_function() {
    let r = counted();
    seed(&r);
    over(&r, 2);
    r.sql(C,r#"INSERT INTO meta VALUES('coverage:wt','{"v":1,"since":0,"files":{}}');
        INSERT INTO states VALUES ('wt',1,'crap','fail',41.25,30,100,'a',2,NULL,NULL),('wt',1,'uncovered','fail',0,NULL,100,'a',2,NULL,NULL);
        INSERT INTO transitions VALUES(NULL,'wt',1,'crap','pass-to-fail','pass','fail',1,41.25,30,2,100),
            (NULL,'wt',1,'uncovered','first-seen-fail',NULL,'fail',NULL,0,NULL,2,100);"#);
    let all = read(&r);
    assert_eq!(
        all.lines,
        [
            "selectTier (src/core/scheduler/tiers.ts:120):",
            "- FAIL complexity: 23, over 20 (ESLint rule)",
            "- FAIL untested: no test runs it in the test's own thread. Squeal does not measure worker threads or child processes.",
            "- FAIL CRAP: 41.3, over 30"
        ]
    );
    assert_eq!(all.title.as_deref(), Some("3 code changes"));
    assert_eq!(
        all.blocking.unwrap(),
        "Squeal policy complexity.blocking is on and 1 function went to fail since this session started: selectTier (src/core/scheduler/tiers.ts:120) over complexity 20 and over CRAP 30 and untested. `my squeal code --changed` lists them."
    );
    assert!(r.ack(all.patch));
    assert!(read(&r).lines.is_empty());
}

/// 032-1319. The parts of a first judgement are written before its summary.
#[test]
fn a_first_judgement_is_told_to_nobody_before_and_after_its_summary() {
    let r = counted();
    let line = seed(&r);
    r.sql(
        C,
        "INSERT INTO meta VALUES('coverage:wt:','1');
        INSERT INTO states VALUES ('wt',1,'crap','fail',41.25,30,2,'a',2,2,100),
            ('wt',1,'uncovered','fail',NULL,NULL,2,'a',2,2,100);",
    );
    let part = read(&r);
    assert!(part.lines.is_empty() && part.blocking.is_none() && part.patch.is_none());
    let mut other = r.me.clone();
    other.consumer.session_id = "later".into();
    let later = r.job(C, seed_code(other, 50, POLICY, vec![])).render("sq");
    assert_eq!(later, line);
    r.sql(
        C,
        r#"DELETE FROM meta WHERE key='coverage:wt:';
        INSERT INTO meta VALUES('coverage:wt','{"v":1,"since":2,"files":{}}');"#,
    );
    let whole = read(&r);
    assert!(whole.lines.is_empty() && whole.blocking.is_none());
}

#[test]
fn exact_shown_failure_does_not_consume_a_later_recovery_or_touch_siblings() {
    let r = counted();
    seed(&r);
    let mut other = r.me.clone();
    other.consumer.agent_id = "sub".into();
    r.job(C, seed_code(other.clone(), 50, POLICY, vec![]));
    over(&r, 2);
    let shown = read(&r);
    let duplicate = read(&r);
    let abandoned = prepare_code(
        &r.scratch,
        Read {
            target: &other,
            ..r.read()
        },
        POLICY,
        Alongside::default(),
    )
    .unwrap();
    assert_eq!(shown.lines, abandoned.lines);
    drop(abandoned);
    r.sql(C,"UPDATE states SET outcome='pass',value=19;
        INSERT INTO transitions VALUES(NULL,'wt',1,'complexity','fail-to-pass','fail','pass',23,19,20,3,5200);");
    assert!(r.ack(shown.patch));
    assert!(!r.ack(duplicate.patch));
    let recovery = read(&r);
    assert_eq!(
        recovery.lines,
        ["PASS complexity: selectTier (src/core/scheduler/tiers.ts:120) is 19, at or under 20"]
    );
    let other_news = prepare_code(
        &r.scratch,
        Read {
            target: &other,
            ..r.read()
        },
        POLICY,
        Alongside::default(),
    )
    .unwrap();
    assert!(other_news.lines.is_empty() && other_news.patch.is_none());
    assert!(r.ack(recovery.patch));
    assert!(!r.ack(read_before_cleanup(&r)));
    assert!(r.mark(C, "seeded:wt:s:main").is_none());
    assert!(r.mark(C, "seeded:wt:s:sub").is_some());
}
fn read_before_cleanup(r: &Rig) -> Option<Patch> {
    over(r, 4);
    let pending = read(r);
    assert_eq!(pending.lines, [FAIL]);
    assert!(r.job(C, cleanup(Side::Code, r.me.clone())));
    pending.patch
}

#[test]
fn standing_and_too_big_are_once_per_change_not_spent_by_a_lost_vote() {
    let r = counted();
    seed(&r);
    over(&r, 2);
    r.sql(
        C,
        r#"INSERT INTO meta VALUES('tooBigEdits:wt','[["big.js",2]]');
        INSERT INTO files VALUES('wt','big.js','b','js',1,614400,2,1);"#,
    );
    let news = || {
        prepare_code(
            &r.scratch,
            r.read(),
            POLICY,
            Alongside {
                test_entries: true,
                ..Default::default()
            },
        )
        .unwrap()
    };
    let first = news();
    assert_eq!(
        first.lines,
        [
            FAIL,
            "big.js is 600 KiB, over the 512 KiB limit (complexity.maxFileBytes); its functions are not counted."
        ]
    );
    assert_eq!(
        first.standing.as_deref(),
        Some(
            "Code: 1 function over 20 that this session was told about; 1 file this session changed is not judged: big.js (600 KiB, over the 512 KiB limit of complexity.maxFileBytes); my squeal code --told lists them."
        )
    );
    let retry = news();
    assert_eq!(retry.standing, first.standing);
    assert_eq!(retry.lines, first.lines);
    assert!(r.ack(retry.patch));
    assert_eq!(
        r.mark(C, "sentSummary:wt:s:main").as_deref(),
        Some(r#"{"told":{"count":1,"threshold":20},"files":[["big.js","over 524288"]]}"#)
    );
    assert!(news().patch.is_none());
    r.sql(C, "UPDATE states SET edited_at=5200,edited_revision=3");
    let still = news();
    assert_eq!(still.changes, 0);
    assert!(still.standing.is_none());
    assert_eq!(
        still.title.as_deref(),
        Some("1 function still over the complexity threshold")
    );
    assert!(r.ack(still.patch));
    r.sql(C, "UPDATE states SET edited_at=5300,edited_revision=4");
    assert!(news().lines.is_empty());
}

#[test]
fn one_failed_side_does_not_swallow_or_acknowledge_the_other() {
    let r = counted();
    seed(&r);
    over(&r, 2);
    let l = StoreKind::Lint;
    r.job(l, seed_lint(r.me.clone(), 50, "sq".into()));
    r.sql(
        l,
        r#"INSERT INTO meta VALUES('lint-failed:wt','config failed.
next'), ('lint-failures:wt','1');"#,
    );
    r.sql(C, "UPDATE counts SET functions='broken'");
    assert!(prepare_code(&r.scratch, r.read(), POLICY, Alongside::default()).is_err());
    let lint = prepare_lint(&r.scratch, r.read()).unwrap();
    assert_eq!(lint.side_notes, ["lint unknown"]);
    assert_eq!(
        lint.lines[0].as_str(),
        Some("Lint: unknown: config failed.")
    );
    assert!(r.ack(lint.patch));
    let valid = r.mark(l, "lint-told:wt:s:main").unwrap();
    r.sql(
        l,
        "UPDATE meta SET value='broken' WHERE key='lint-told:wt:s:main'",
    );
    assert!(prepare_lint(&r.scratch, r.read()).is_err());
    r.sql(C, "UPDATE counts SET functions='[]'");
    let code = read(&r);
    assert_eq!(
        code.lines,
        ["FAIL complexity: selectTier (src/core/scheduler/tiers.ts) is 23, over 20 (ESLint rule)"]
    );
    assert!(r.ack(code.patch));
    r.sql(
        l,
        format!("UPDATE meta SET value='{valid}' WHERE key='lint-told:wt:s:main'"),
    );
    assert!(prepare_lint(&r.scratch, r.read()).unwrap().lines.is_empty());
    assert!(read(&r).lines.is_empty());
}
