use super::*;
use squeal_daemon::writer::snapshot;
use squeal_json::{Value, object, parse, to_string};

const TS: &[(&str, &str)] = &[
    ("consumer-version", r#""0.1.812""#),
    ("view-mark", r#"{"mark":1,"at":10}"#),
    ("liveness-told", r#"{"startingSince":1}"#),
    ("revision-told", "1"),
    ("commit-told", r#""abc""#),
    ("counts-owed", "true"),
    ("revision-registered", "1"),
    ("edits", r#"{"since":1}"#),
    ("turn", r#"{"turn":"in-turn"}"#),
    (
        "harness-process",
        r#"{"pid":1,"startTime":2,"pidNamespace":"ns"}"#,
    ),
    ("group-tiers-told", r#""[]""#),
    ("registration-owed", r#"{"primer":false}"#),
];

fn seed(tx: &Transaction<'_>) -> Result<()> {
    tx.execute_batch(
        "INSERT INTO consumers VALUES ('root','session','main',10,11,12);
        INSERT INTO consumer_views VALUES ('root','session','main',1,'fail','F',11);",
    )
}

fn raw_meta(tx: &Transaction<'_>, name: &str) -> Result<String> {
    tx.query_one("SELECT value FROM meta WHERE key=?", [name], |r| r.get(0))
}

fn meta(tx: &Transaction<'_>, name: &str) -> Result<Value> {
    Ok(parse(&raw_meta(tx, &format!("{name}:root"))?).unwrap())
}

fn assert_untouched(tx: &Transaction<'_>) -> Result<()> {
    assert!(
        tx.prepare(
            "SELECT 1 FROM consumers JOIN consumer_views USING(worktree_id,session_id,agent_id)
        WHERE session_id='session' AND last_delivered_at=12 AND told_at=11"
        )?
        .exists([])?
    );
    assert!(main_key().resolve(tx).is_err());
    Ok(())
}

#[test]
fn legacy_cleanup_preserves_native_sibling_and_parked_keys() {
    let (_tmp, scratch, _guard) = fixture_in(true);
    let w = Writers::open(&scratch).unwrap();
    let (native, original) = write(&w, |tx| {
        state(tx, 1, "fail")?;
        let native = open(tx, &peer(), &Origin::InTurn { primed: true }, &facts(20))?.consumer;
        seed(tx)?;
        let mut original = Vec::new();
        for (prefix, raw) in TS {
            let name = format!("{prefix}:root");
            tx.execute("INSERT OR IGNORE INTO meta VALUES (?, '{}')", [&name])?;
            let Value::Object(mut row) = meta(tx, prefix)? else {
                panic!()
            };
            original.push((*prefix, Value::Object(row.clone())));
            row.insert("session\nmain", parse(raw).unwrap());
            tx.execute(
                "UPDATE meta SET value=? WHERE key=?",
                [to_string(&row.into()), name],
            )?;
        }
        tx.execute_batch(r#"INSERT OR REPLACE INTO meta VALUES
            ('registered-keys:root','{"snapshots":[{"ts":"a"},{"rust":"b"}],"slots":{"session\nmain":0,"other\nmain":1,"parked\nmain":1}}'),
            ('revision-registered-left:root','{"parked\nmain":{"since":1,"leftTime":10}}');"#)?;
        Ok((native, original))
    });
    w.close().unwrap();
    snapshot(&scratch, StoreKind::Main, assert_untouched).unwrap();
    let w = Writers::open(&scratch).unwrap();
    write(&w, move |tx| {
        let live = candidates(tx, "root")?;
        assert_eq!(live.len(), 1);
        assert!(live[0].pin == native);
        assert_eq!(native.harness(tx)?, squeal_hooks::Harness::ClaudeCode);
        native.turn_stamp(tx)?;
        assert_eq!(native.keys(tx)?, object! {"rust"=>"b"});
        assert_eq!(
            meta(tx, "registered-keys")?,
            parse(r#"{"snapshots":[{"rust":"b"}],"slots":{"other\nmain":0,"parked\nmain":0}}"#)
                .unwrap()
        );
        assert_eq!(
            meta(tx, "revision-registered-left")?,
            parse(r#"{"parked\nmain":{"since":1,"leftTime":10}}"#).unwrap()
        );
        for (prefix, expected) in &original {
            assert_eq!(meta(tx, prefix)?, *expected, "{prefix}");
        }
        let view: (String, i64) =
            tx.query_one("SELECT session_id,told_at FROM consumer_views", [], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })?;
        assert_eq!(view, ("other".into(), 20));
        assert!(main_key().resolve(tx)?.is_none());
        let resumed = open(tx, &main_key(), &start("resume"), &facts(30))?;
        assert!(!resumed.kept);
        assert_eq!(resumed.consumer.registered_at(), 30);
        assert!(resumed.consumer.current(tx)?);
        assert!(native.current(tx)?);
        Ok(())
    });
    w.close().unwrap();
}

#[test]
fn legacy_cleanup_requires_three_unambiguous_absences() {
    for (prefix, raw) in [
        ("generation", "["),
        ("harness", "null"),
        ("turn", "[]"),
        ("generation", r#"{"session\nmain":"bad"}"#),
        ("turn", r#"{"session\nmain":null}"#),
        ("harness", r#"{"session\nmain":"codex"}"#),
    ] {
        let (_tmp, scratch, _guard) = fixture_in(true);
        let w = Writers::open(&scratch).unwrap();
        write(&w, move |tx| {
            seed(tx)?;
            tx.execute(
                "INSERT INTO meta VALUES (?, ?)",
                (format!("dev.consumer-{prefix}:root"), raw),
            )
        });
        w.close().unwrap();
        Writers::open(&scratch).unwrap().close().unwrap();
        snapshot(&scratch, StoreKind::Main, assert_untouched).unwrap();
    }
}

#[test]
fn legacy_cleanup_runs_only_at_live_writer_startup() {
    for live in [false, true] {
        let (_tmp, scratch, _guard) = fixture_in(live);
        let w = Writers::open(&scratch).unwrap();
        write(&w, seed);
        w.close().unwrap();
        snapshot(&scratch, StoreKind::Main, assert_untouched).unwrap();
        Writers::open(&scratch).unwrap().close().unwrap();
        snapshot(&scratch, StoreKind::Main, |tx| {
            if !live {
                return assert_untouched(tx);
            }
            assert!(main_key().resolve(tx)?.is_none());
            assert!(!tx.prepare("SELECT 1 FROM consumer_views")?.exists([])?);
            assert!(
                !tx.prepare("SELECT 1 FROM meta WHERE key='registered-keys:root'")?
                    .exists([])?
            );
            Ok(())
        })
        .unwrap();
    }
}

#[test]
fn legacy_cleanup_is_scoped_by_root_and_preserves_ambiguous_snapshot_references() {
    let (_tmp, scratch, _guard) = fixture_in(true);
    let w = Writers::open(&scratch).unwrap();
    write(&w, |tx| {
        seed(tx)?;
        tx.execute_batch(r#"
            INSERT INTO consumers VALUES ('root','session','sub',10,11,NULL),
                                         ('linked','session','main',10,11,NULL);
            INSERT INTO meta VALUES
              ('dev.consumer-turn:linked','['),
              ('dev.consumer-generation:root','{}'),
              ('registered-keys:root','{"snapshots":[{"ts":"a"}],"slots":{"session\nmain":0,"session\nsub":0,"damaged\nmain":7}}'),
              ('edits:root','{"session\nsub":{"since":1},"session\nmain":{"since":1}}'),
              ('turn:root','{ "unrelated\nmain": {} }');"#)
    });
    w.close().unwrap();
    Writers::open(&scratch).unwrap().close().unwrap();
    snapshot(&scratch, StoreKind::Main, |tx| {
        assert!(candidates(tx, "root")?.is_empty());
        assert!(Key::new("linked", "session", "main")?.resolve(tx).is_err());
        assert_eq!(meta(tx, "edits")?, object! {});
        assert_eq!(
            meta(tx, "registered-keys")?,
            parse(r#"{"snapshots":[{"ts":"a"}],"slots":{"damaged\nmain":7}}"#).unwrap()
        );
        assert_eq!(raw_meta(tx, "turn:root")?, r#"{ "unrelated\nmain": {} }"#);
        Ok(())
    })
    .unwrap();
}

fn restart_mixed(
    extra: impl Fn(&Transaction<'_>) -> Result<()> + Send + 'static,
    check: impl FnOnce(&Transaction<'_>) -> Result<()>,
) {
    let (_tmp, scratch, _guard) = fixture_in(true);
    let w = Writers::open(&scratch).unwrap();
    let native = write(&w, move |tx| {
        let native = open(tx, &peer(), &Origin::InTurn { primed: true }, &facts(20))?.consumer;
        seed(tx)?;
        tx.execute_batch(
            r#"
            INSERT INTO consumers VALUES ('linked','session','main',10,11,12);
            INSERT INTO consumer_views VALUES ('linked','session','main',1,'fail','F',11);
            INSERT INTO meta VALUES
              ('liveness-told:linked','{"session\nmain":{"startingSince":1}}'),
              ('edits-late:linked','{"session\nmain":true}');"#,
        )?;
        extra(tx)?;
        Ok(native)
    });
    w.close().unwrap();
    Writers::open(&scratch).unwrap().close().unwrap();
    snapshot(&scratch, StoreKind::Main, |tx| {
        assert!(native.current(tx)?);
        assert!(main_key().resolve(tx)?.is_none());
        assert!(
            Key::new("linked", "session", "main")?
                .resolve(tx)?
                .is_none()
        );
        assert!(
            !tx.prepare("SELECT 1 FROM consumer_views WHERE session_id='session'")?
                .exists([])?
        );
        for name in ["liveness-told:linked", "edits-late:linked"] {
            assert_eq!(raw_meta(tx, name)?, "{}", "{name}");
        }
        check(tx)
    })
    .unwrap();
}

#[test]
fn mixed_restart_preserves_unreadable_public_maps() {
    for (name, raw) in [
        ("edits:linked", "["),
        ("view-mark:linked", "null"),
        ("revision-registered:linked", "["),
        ("registered:linked", "["),
        ("registered-keys:linked", "["),
    ] {
        restart_mixed(
            move |tx| {
                tx.execute("INSERT INTO meta VALUES (?,?)", [name, raw])?;
                Ok(())
            },
            |tx| {
                assert_eq!(raw_meta(tx, name)?, raw, "{name}");
                Ok(())
            },
        );
    }
}

#[test]
fn mixed_restart_preserves_unrepresentable_identities() {
    for session in ["line\nbreak", "nul\0byte", ""] {
        let slot = format!("{session}\nmain");
        let original = to_string(&object! {slot.as_str()=>"0.1.812"});
        let version = original.clone();
        restart_mixed(
            move |tx| {
                tx.execute(
                    "INSERT INTO consumers VALUES ('linked',?,'main',10,11,12)",
                    [session],
                )?;
                tx.execute(
                    "INSERT INTO consumer_views VALUES ('linked',?,'main',1,'fail','F',11)",
                    [session],
                )?;
                tx.execute(
                    "INSERT INTO meta VALUES ('consumer-version:linked',?)",
                    [&version],
                )?;
                Ok(())
            },
            |tx| {
                let mut preserved = tx.prepare(
                    "SELECT 1 FROM consumers JOIN consumer_views USING(worktree_id,session_id,agent_id)
                     WHERE worktree_id='linked' AND session_id=? AND agent_id='main'
                       AND last_delivered_at=12 AND told_at=11",
                )?;
                assert!(preserved.exists([session])?);
                assert_eq!(raw_meta(tx, "consumer-version:linked")?, original);
                Ok(())
            },
        );
    }
}

#[test]
fn expiry_skips_unrepresentable_sessions_but_not_damaged_native_pins() {
    let (_tmp, scratch, _guard) = fixture_in(true);
    let w = Writers::open(&scratch).unwrap();
    let native = write(&w, |tx| {
        let native = open(tx, &peer(), &start("startup"), &facts(20))?.consumer;
        tx.execute(
            "INSERT INTO consumers VALUES ('root',?,'main',10,11,12)",
            ["line\nbreak"],
        )?;
        tx.execute(
            "INSERT INTO consumer_views VALUES ('root',?,'main',1,'fail','F',11)",
            ["line\nbreak"],
        )?;
        tx.execute(
            "INSERT OR REPLACE INTO meta VALUES ('edits:root',?)",
            [r#"{"line\nbreak\nmain":{"since":1}}"#],
        )?;
        Ok(native)
    });
    w.close().unwrap();
    let w = Writers::open(&scratch).unwrap();
    write(&w, move |tx| {
        let live = candidates(tx, "root").unwrap();
        assert_eq!(live.len(), 1);
        assert!(live[0].pin == native);
        let mut rows = tx.prepare(
            "SELECT 1 FROM consumers JOIN consumer_views USING(worktree_id,session_id,agent_id)
             WHERE worktree_id='root' AND session_id=? AND agent_id='main'
               AND last_delivered_at=12 AND told_at=11",
        )?;
        assert!(rows.exists(["line\nbreak"])?);
        assert_eq!(
            raw_meta(tx, "edits:root")?,
            r#"{"line\nbreak\nmain":{"since":1}}"#
        );
        tx.execute(
            "DELETE FROM meta WHERE key='dev.consumer-generation:root'",
            [],
        )?;
        assert!(matches!(
            candidates(tx, "root"),
            Err(rusqlite::Error::InvalidQuery)
        ));
        Ok(())
    });
    w.close().unwrap();
}
