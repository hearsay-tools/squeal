use rusqlite::{Connection, Result};
use squeal_lint::{core::*, store::*};
use squeal_store::{StoreKind, dump, read};

fn schema(db: &Connection) -> Result<Vec<String>> {
    db.prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY name")?
        .query_map([], |r| r.get(0))?
        .collect()
}
#[test]
fn exact_contract_and_pragmas() -> Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let db = LintStore::open_scratch(tmp.path())?;
    let contract = Connection::open_in_memory()?;
    contract.execute_batch(
        include_str!("../../../../../test/contracts/store/schema.sql")
            .split_once("-- database: lint.sqlite")
            .unwrap()
            .1,
    )?;
    assert_eq!(schema(db.connection())?, schema(&contract)?);
    for (name, expected) in [
        ("user_version", 1),
        ("auto_vacuum", 2),
        ("page_size", 4096),
        ("busy_timeout", 1000),
        ("cache_size", -2048),
        ("cache_spill", 0),
        ("temp_store", 2),
        ("synchronous", 1),
        ("journal_size_limit", 67108864),
    ] {
        assert_eq!(
            db.connection()
                .pragma_query_value(None, name, |r| r.get::<_, i64>(0))?,
            expected,
            "{name}"
        );
    }
    assert_eq!(
        db.connection()
            .pragma_query_value(None, "journal_mode", |r| r.get::<_, String>(0))?,
        "wal"
    );
    Ok(())
}

#[test]
fn scratch_round_trip_all_tables_and_read_only_dump() -> Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let db = LintStore::open_scratch(tmp.path())?;
    let check = LintCheckId {
        path: "src/a.ts".into(),
        tool: LintTool::Oxlint,
    };
    let findings = eslint_findings(
        &[EslintMessage {
            rule_id: None,
            severity: 2,
            message: "🐈\nerr".into(),
            line: None,
            column: None,
        }],
        "",
    );
    let fp = lint_fingerprint(&findings);
    let r = LintResult {
        check: check.clone(),
        key: "k".into(),
        outcome: JudgedOutcome::Fail,
        findings: findings.clone(),
        fingerprint: fp.clone(),
        tool_version: "1.90".into(),
        linted_at: 20,
    };
    let s = LintKnownState {
        worktree_id: "w".into(),
        check: check.clone(),
        outcome: LintOutcome::Pending,
        judged: Some(LintJudged {
            key: "k".into(),
            outcome: r.outcome,
            fingerprint: fp.clone(),
            blob: "b".into(),
            revision: 2,
        }),
        stale: true,
        reason: None,
        changed_at: 2,
    };
    let t = LintTransition {
        worktree_id: "w".into(),
        check: check.clone(),
        change: lint_transition(None, Some(&findings), LintCause::Edit).unwrap(),
        revision: 2,
        at: 20,
    };
    let c = Consumer {
        worktree_id: "w".into(),
        session_id: "s".into(),
        agent_id: "a".into(),
    };
    let v = LintViewEntry {
        check: check.clone(),
        outcome: LintOutcome::Fail,
        fingerprint: fp,
        told: LintTold::Full,
        told_at: 21,
    };
    db.transaction(|| {
        db.set_meta("lint-x:w", "a")?;
        let inner: Result<()> = db.transaction(|| {
            db.delete_meta("lint-x:w")?;
            Err(rusqlite::Error::QueryReturnedNoRows)
        });
        assert!(inner.is_err());
        db.put_result(&r, 20)?;
        db.use_result(&check, "k", 21)?;
        db.upsert_states(std::slice::from_ref(&s))?;
        db.append(std::slice::from_ref(&t))?;
        db.write_views(&c, std::slice::from_ref(&v))
    })?;
    let dump = read(db.path(), StoreKind::Lint, dump::rows).unwrap();
    assert_eq!(dump.len(), 6);
    let json = r#"[{"rule":null,"message":"🐈\nerr","severity":"error","line":0,"column":0,"lineHash":"da39a3ee5e6b4b0d"}]"#;
    // Compare each column read by the independent reader, including the SQL
    // NULLs and the used_at touched by use_result (not exposed by result()).
    use squeal_json::{Value, array};
    let fp = v.fingerprint.as_deref();
    let expected = [
        ("checks", array![1_i64, "src/a.ts", "oxlint"]),
        ("meta", array!["lint-x:w", "a"]),
        (
            "results",
            array![1_i64, "k", "fail", json, fp, "1.90", 20_i64, 21_i64],
        ),
        (
            "states",
            array![
                "w",
                1_i64,
                "pending",
                "k",
                "fail",
                fp,
                "b",
                2_i64,
                1_i64,
                Value::Null,
                2_i64
            ],
        ),
        (
            "transitions",
            array![
                1_i64,
                "w",
                1_i64,
                "first-seen-fail",
                json,
                "[]",
                2_i64,
                20_i64
            ],
        ),
        (
            "views",
            array!["w", "s", "a", 1_i64, "fail", fp, "full", 21_i64],
        ),
    ];
    for (line, (table, values)) in dump.iter().zip(expected) {
        let record = squeal_json::parse(line).unwrap();
        assert_eq!(record["table"], table);
        let row = record["row"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(_, v)| {
                v.get("text")
                    .or_else(|| v.get("integer"))
                    .unwrap_or(v)
                    .clone()
            })
            .collect();
        assert_eq!(Value::Array(row), values, "{table}");
    }
    for (i, key) in [(2, "findings"), (4, "added")] {
        let row = squeal_json::parse(&dump[i]).unwrap();
        assert_eq!(row["row"][key]["text"], json);
        assert_eq!(row["decoded"][key], squeal_json::parse(json).unwrap());
    }
    assert_eq!(db.meta("lint-x:w")?.unwrap(), "a");
    assert_eq!(db.result(&check, "k")?, Some(r));
    assert_eq!(
        db.states(
            "w",
            LintStateFilter {
                paths: Some(&[check.path.clone(), check.path.clone()]),
                outcome: Some(LintOutcome::Pending),
                tool: Some(check.tool)
            }
        )?,
        [s]
    );
    assert_eq!(db.history("w", &check)?, [t]);
    assert_eq!(db.after("w", 0)?, db.latest("w")?);
    assert_eq!(db.views(&c)?, [v]);
    let live = Live {
        worktrees: vec![("w".into(), "/root".into())],
        consumers: vec![],
    };
    let p = db.prune(100, 0, &live)?;
    assert_eq!(p.views_removed, 1);
    assert_eq!(p.results_removed, 0);
    let p = db.prune(100, 0, &Live::default())?;
    assert_eq!(
        (p.worktrees_removed, p.results_removed, p.checks_removed),
        (1, 1, 1)
    );
    assert!(
        read(db.path(), StoreKind::Lint, dump::rows)
            .unwrap()
            .is_empty()
    );
    Ok(())
}

#[test]
fn prune_rechecks_under_lock_and_continues_after_retained_keys() -> Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let db = LintStore::open_scratch(tmp.path())?;
    for i in 0..300 {
        db.set_meta(&format!("lint-x:w:{i}"), "v")?;
    }
    db.set_meta("oxlint.cache:/other", "v")?;
    let live = std::cell::Cell::new(false);
    db.prune_slices(
        0,
        0,
        || {
            Ok(if live.get() {
                Live {
                    worktrees: vec![("w".into(), "/root".into())],
                    consumers: vec![],
                }
            } else {
                Live::default()
            })
        },
        || {
            assert!(db.connection().is_autocommit());
            live.set(true)
        },
    )?;
    assert_eq!(db.meta("oxlint.cache:/other")?, None);
    assert_eq!(
        db.connection()
            .query_row("SELECT count(*) FROM meta", [], |r| r.get::<_, i64>(0))?,
        300
    );
    Ok(())
}

#[test]
fn symlinked_parent_allowed_but_database_leaf_is_not_followed() -> Result<()> {
    let tmp = tempfile::tempdir().unwrap();
    let alias = tmp.path().join("alias");
    let real = tmp.path().join("real");
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &alias).unwrap();
    let db = LintStore::open_scratch(&alias)?;
    std::os::unix::fs::symlink(db.path(), tmp.path().join("lint.sqlite")).unwrap();
    assert!(LintStore::open_scratch(tmp.path()).is_err());
    Ok(())
}

mod borrowed;
