use super::*;
use rusqlite::{Error, TransactionBehavior};
use squeal_lint::surface::*;

#[test]
fn borrowed_writes_belong_to_the_outer_transaction() -> Result<()> {
    let mut db = Connection::open_in_memory()?;
    db.execute_batch(include_str!("../../../src/store/v1.sql"))?;
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    let lint = LintTx::new(&tx);
    // A nested BEGIN fails before the INSERT. A nested savepoint rolls the
    // INSERT back on error. Only the caller's transaction must do either.
    let failed: Result<()> = lint.transaction(|| {
        lint.set_meta("test", "1")?;
        Err(Error::QueryReturnedNoRows)
    });
    assert!(matches!(failed, Err(Error::QueryReturnedNoRows)));
    assert_eq!(lint.meta("test")?.as_deref(), Some("1"));
    tx.rollback()?;
    assert_eq!(
        db.query_row("SELECT count(*) FROM meta", [], |r| r.get::<_, i64>(0))?,
        0
    );
    Ok(())
}

fn publish(db: &LintStore<impl LintConnection>) -> Result<()> {
    let consumer = Consumer {
        worktree_id: "w".into(),
        session_id: "s".into(),
        agent_id: "a".into(),
    };
    register_lint(db, &consumer, 1)?;
    let check = LintCheckId {
        path: "test.js".into(),
        tool: LintTool::Eslint,
    };
    let findings = eslint_findings(
        &[EslintMessage {
            rule_id: None,
            severity: 2,
            message: "error".into(),
            line: None,
            column: None,
        }],
        "",
    );
    let fingerprint = lint_fingerprint(&findings);
    db.put_result(
        &LintResult {
            check: check.clone(),
            key: "k".into(),
            outcome: JudgedOutcome::Fail,
            findings: findings.clone(),
            fingerprint: fingerprint.clone(),
            tool_version: "10".into(),
            linted_at: 2,
        },
        2,
    )?;
    db.upsert_states(&[LintKnownState {
        worktree_id: "w".into(),
        check: check.clone(),
        outcome: LintOutcome::Fail,
        judged: Some(LintJudged {
            key: "k".into(),
            outcome: JudgedOutcome::Fail,
            fingerprint,
            blob: "b".into(),
            revision: 2,
        }),
        stale: false,
        reason: None,
        changed_at: 2,
    }])?;
    db.append(&[LintTransition {
        worktree_id: "w".into(),
        check,
        change: lint_transition(None, Some(&findings), LintCause::Edit).unwrap(),
        revision: 2,
        at: 2,
    }])?;
    let news = read_lint_news(db, &consumer, 3, None, Default::default())?;
    let ack = news.ack.unwrap();
    assert!(acknowledge_lint(db, &consumer, &ack)?);
    assert!(!acknowledge_lint(db, &consumer, &ack)?);
    assert_eq!(db.views(&consumer)?.len(), 1);
    Ok(())
}

#[test]
fn results_transitions_and_acknowledgements_rollback_together() -> Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let standalone = LintStore::open_scratch(tmp.path())?;
    standalone.transaction(|| publish(&standalone))?;
    let other = tempfile::tempdir().unwrap();
    let scratch = LintStore::open_scratch(other.path())?;
    let mut db = Connection::open(scratch.path())?;
    let rows = |store: &LintStore| read(store.path(), StoreKind::Lint, dump::rows).unwrap();
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    publish(&LintTx::new(&tx))?;
    tx.rollback()?;
    assert!(rows(&scratch).is_empty());
    let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
    publish(&LintTx::new(&tx))?;
    tx.commit()?;
    assert_eq!(rows(&scratch), rows(&standalone));
    Ok(())
}
