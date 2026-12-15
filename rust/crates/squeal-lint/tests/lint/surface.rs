use squeal_lint::{core::*, store::*, surface::*};

fn entry() -> LintNewsEntry {
    LintNewsEntry {
        check: LintCheckId {
            path: "src/a.ts".into(),
            tool: LintTool::Eslint,
        },
        change: LintChange {
            kind: LintChangeKind::PassToFail,
            added: vec![LintFinding {
                rule: Some("no-unused-vars".into()),
                message: "'count' is assigned a value but never used.".into(),
                severity: LintSeverity::Error,
                line: 1,
                column: 1,
                line_hash: line_hash(""),
            }],
            removed: vec![],
        },
        findings: Some(2),
        revision: 3,
        stale: false,
    }
}
#[test]
fn examples() {
    let mut e = entry();
    assert_eq!(
        lint_entry_line(&e),
        "FAIL lint: src/a.ts: 2 findings, +1 no-unused-vars ('count' is assigned a value but never used.)"
    );
    e.check.tool = LintTool::Oxlint;
    e.change.kind = LintChangeKind::Removed;
    assert_eq!(
        lint_entry_line(&e),
        "RESOLVED lint: src/a.ts (oxlint): deleted or no longer linted"
    );
}

mod oracle;
fn consumer() -> Consumer {
    Consumer {
        worktree_id: "w".into(),
        session_id: "s".into(),
        agent_id: "a".into(),
    }
}
fn state(path: &str, tool: LintTool) -> LintKnownState {
    LintKnownState {
        worktree_id: "w".into(),
        check: LintCheckId {
            path: path.into(),
            tool,
        },
        outcome: LintOutcome::Fail,
        judged: Some(LintJudged {
            key: "key".into(),
            outcome: JudgedOutcome::Fail,
            fingerprint: Some("fp".into()),
            blob: squeal_keys::files::blob_hash(b"abc", squeal_keys::files::ObjectFormat::Sha1),
            revision: 3,
        }),
        stale: false,
        reason: None,
        changed_at: 3,
    }
}
fn fail(db: &LintStore, s: &LintKnownState) -> rusqlite::Result<()> {
    let t = LintTransition {
        worktree_id: "w".into(),
        check: s.check.clone(),
        change: entry().change,
        revision: 3,
        at: 4000,
    };
    db.put_result(
        &LintResult {
            check: t.check.clone(),
            key: "key".into(),
            outcome: JudgedOutcome::Fail,
            findings: t.change.added.clone(),
            fingerprint: Some("fp".into()),
            tool_version: "9".into(),
            linted_at: 4000,
        },
        4000,
    )?;
    db.upsert_states(std::slice::from_ref(s))?;
    db.append(&[t])
}
fn keyed(db: &LintStore) -> rusqlite::Result<()> {
    for key in ["lint-cursor:w", "lint-cursor:w:oxlint"] {
        db.set_meta(key, r#"{"revision":3,"environment":"env"}"#)?;
    }
    Ok(())
}
#[test]
fn defers_one_tool_without_losing_its_transition_and_rejects_old_ack() -> rusqlite::Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let db = LintStore::open_scratch(tmp.path())?;
    let c = consumer();
    keyed(&db)?;
    register_lint(&db, &c, 100)?;
    let a = state("a.js", LintTool::Eslint);
    let mut b = state("a.js", LintTool::Oxlint);
    b.outcome = LintOutcome::Pending;
    fail(&db, &a)?;
    fail(&db, &b)?;
    let initial = read_lint_news(&db, &c, 200, None, Default::default())?;
    let ack = initial.ack.unwrap();
    assert_eq!(ack.mark.deferred, [(b.check.clone(), 0)]);
    assert_eq!(initial.news.unwrap().entries.len(), 1);
    assert!(acknowledge_lint(&db, &c, &ack)?);
    assert_eq!(
        db.meta(&told_key(&c))?.unwrap(),
        r#"{"transition":2,"keying":0,"deferred":[["a.js",0,"oxlint"]],"failures":0,"offs":0}"#
    );
    b.outcome = LintOutcome::Fail;
    db.upsert_states(&[b])?;
    let next = tell_lint(&db, &c, 300, None)?.unwrap();
    assert_eq!(next.entries[0].check.tool, LintTool::Oxlint);
    assert!(!acknowledge_lint(&db, &c, &ack)?);
    assert_eq!(db.views(&c)?.len(), 2);
    assert!(tell_lint(&db, &c, 400, None)?.is_none());
    Ok(())
}
#[test]
fn quiet_config_summary_reseeds_and_clean_stop_waits_to_ride() -> rusqlite::Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let db = LintStore::open_scratch(tmp.path())?;
    let c = consumer();
    keyed(&db)?;
    register_lint(&db, &c, 100)?;
    let mut s = state("a.js", LintTool::Eslint);
    s.outcome = LintOutcome::Pending;
    fail(&db, &s)?;
    db.set_meta("lint-quiet:w", r#"["a.js"]"#)?;
    db.set_meta(
        "lint-keying:w",
        r#"{"seq":1,"mode":"config","revision":3,"at":10,"transition":1}"#,
    )?;
    assert!(tell_lint(&db, &c, 200, None)?.is_none());
    s.outcome = LintOutcome::Fail;
    db.upsert_states(std::slice::from_ref(&s))?;
    let news = tell_lint(&db, &c, 300, None)?.unwrap();
    assert_eq!(
        lint_lines(&news, "squeal"),
        ["Lint config changed: 1 file with findings now; squeal lint lists them."]
    );
    assert_eq!(db.views(&c)?[0].told, LintTold::Count);
    db.remove_states("w", &[s.check])?;
    db.set_meta(
        "lint-keying:w",
        r#"{"seq":2,"mode":"config","revision":4,"at":11,"transition":1}"#,
    )?;
    let stop = read_lint_news(
        &db,
        &c,
        400,
        None,
        LintBoundary {
            stop: true,
            ride: false,
        },
    )?;
    assert!(stop.ack.is_none() && stop.news.is_none());
    assert_eq!(
        tell_lint(&db, &c, 500, None)?
            .unwrap()
            .summary
            .unwrap()
            .failing,
        0
    );
    assert!(db.views(&c)?.is_empty());
    Ok(())
}
#[test]
fn capped_and_gap_changes_update_view_but_do_not_repeat() -> rusqlite::Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let db = LintStore::open_scratch(tmp.path())?;
    let c = consumer();
    keyed(&db)?;
    for n in 0..7 {
        fail(&db, &state(&format!("{n}.js"), LintTool::Oxlint))?;
    }
    let news = tell_lint(&db, &c, 100, None)?.unwrap();
    assert_eq!(news.more, 2);
    assert_eq!(lint_changes(&news), 7);
    assert_eq!(
        db.views(&c)?
            .iter()
            .filter(|v| v.told == LintTold::Full)
            .count(),
        5
    );
    let c = Consumer {
        session_id: "other".into(),
        ..c
    };
    let gap = CodeBound {
        since: 0,
        gaps: vec![(2, 3)],
    };
    assert!(tell_lint(&db, &c, 200, Some(&gap))?.is_none());
    assert!(tell_lint(&db, &c, 300, None)?.is_none());
    assert_eq!(db.views(&c)?.len(), 7);
    drop_lint(&db, std::slice::from_ref(&c))?;
    assert!(read_told(&db, &c)?.is_none());
    Ok(())
}
#[test]
fn source_never_creates_and_refuses_new_schema() -> rusqlite::Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let source = LintStoreSource {
        scratch: tmp.path(),
        enabled: true,
        blocking: false,
        busy_timeout: std::time::Duration::ZERO,
    };
    assert_eq!(
        source.status("w", 0, None).unwrap().linting,
        Some(LintProgress::default())
    );
    assert!(!tmp.path().join("lint.sqlite").exists());
    let db = LintStore::open_scratch(tmp.path())?;
    db.connection().execute_batch("PRAGMA user_version=9")?;
    assert_eq!(
        source
            .status("w", 0, None)
            .unwrap()
            .reasons
            .unreadable
            .as_deref(),
        Some("a newer Squeal made it (schema 9; this one reads 1)")
    );
    assert!(
        LintStoreSource {
            enabled: false,
            ..source
        }
        .status("w", 0, None)
        .is_none()
    );
    Ok(())
}

#[test]
fn named_wait_checks_revision_before_reading_bytes_and_never_uses_a_stale_blob()
-> rusqlite::Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let db = LintStore::open_scratch(tmp.path())?;
    fail(&db, &state("a.js", LintTool::Eslint))?;
    keyed(&db)?;
    let files = ["a.js".to_owned(), "new.js".to_owned()];
    let behind = named_lint_of(
        &db,
        "w",
        0,
        4,
        &files,
        |_| true,
        |_| panic!("revision not keyed"),
    )?
    .unwrap();
    assert_eq!(named_lint_waits(Some(&behind)), 4);
    let changed =
        named_lint_of(&db, "w", 0, 3, &files, |_| true, |_| Some(b"xyz".to_vec()))?.unwrap();
    assert_eq!(named_lint_waits(Some(&changed)), 1);
    assert_eq!(changed["files"][0]["waits"], "keying");
    db.set_meta("lint-off:w", "missing")?;
    let closed = named_lint_of(&db, "w", 0, 3, &files, |_| true, |_| panic!("tool off"))?.unwrap();
    assert_eq!(closed["files"][0]["reason"], "lint is off: missing");
    Ok(())
}
