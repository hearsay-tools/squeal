use super::*;
use squeal_states::model::Origin as Source;
use squeal_text::detail::checks::Validity;

fn populated(tx: &Transaction<'_>, root: &str) -> Result<String> {
    let id = ledger::register(tx, root, &format!("{root}/.git"), true, 1)?;
    tx.execute(
        "INSERT INTO revisions VALUES(?,7,7,NULL,0,'watch','[]')",
        [&id],
    )?;
    for (n, name) in [(21, "x.test.mjs"), (1, "slow.test.mjs")] {
        tx.execute(
            "INSERT INTO test_file_keys VALUES(?,'app',?,'K',7,NULL)",
            [id.as_str(), name],
        )?;
        for i in 0..n {
            tx.execute("INSERT INTO checks(kind,project,test_path,full_name,templated,first_seen_at) VALUES('test','app',?,?,0,1)", (name,format!("case{i}")))?;
            let outcome = if n == 1 { "pass" } else { "fail" };
            tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity,observed_at,summary,origin_kind) VALUES(?,last_insert_rowid(),?,'current',7,?,'own')", (&id,outcome,"x".repeat(300)))?;
        }
    }
    tx.execute_batch("UPDATE known_states SET origin_kind='inherited',origin_worktree='peer',origin_commit='commit' WHERE check_id=1;
        UPDATE known_states SET origin_kind=NULL,origin_worktree='import:ci' WHERE check_id=2;")?;
    Ok(id)
}

fn opened(consumer: Pin) -> Opened {
    Opened {
        consumer,
        kept: false,
        removed: vec![],
    }
}

fn marks(tx: &Transaction<'_>, pin: &Pin, group: &str, slow: &str) -> Result<()> {
    for (slot, expected) in [(Slot::Groups, group), (Slot::SlowTier, slow)] {
        assert_eq!(
            pin.read(tx, slot)?.stored().unwrap().as_str(),
            Some(expected)
        );
    }
    Ok(())
}

#[test]
fn recorded_marks_survive_repeat_payment_and_stop_then_report_real_not_run_once() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let name = "w".repeat(5000);
    fs::write(
        tmp.path().join("squeal.config.json"),
        format!(
            r#"{{
        "nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],
        "checks":[{{"name":"{name}","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"manual"}}],
        "slow":{{"include":["**/slow.test.mjs"]}}
    }}"#
        ),
    )
    .unwrap();
    let w = Writers::open(&s).unwrap();
    let ext = inputs(&s, &e, 10);
    assert!(
        ext.policy().problems.is_empty(),
        "{:?}",
        ext.policy().problems
    );
    let root = e.root().to_str().unwrap().to_string();
    write(&w, move |tx| {
        let id = populated(tx, &root)?;
        let key = Key::new(&id, "s", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::ClaudeCode)?;
        // TS 0.1.811 slow-told.ts: groupTiersState and slowTierState.
        let group = format!(r#"[["{name}","current"]]"#);
        let slow = "[1,1,0,0,7,null]";
        assert!(facts.groups.as_ref().unwrap().as_str() == Some(&group));
        assert_eq!(facts.slow_tier.as_ref().unwrap().as_str(), Some(slow));
        let first = open(
            tx,
            &key,
            &Origin::Start {
                source: Some("startup".into()),
            },
            &facts,
        )?;
        seed.save(tx, &first)?;
        let old = first.consumer;
        marks(tx, &old, &group, slow)?;
        let (facts, seed) = ext.read(tx, &key, Harness::ClaudeCode)?;
        let next = opened(old.repeat_owed(tx, &facts)?.unwrap());
        forget(tx, &old)?;
        seed.save(tx, &next)?;
        let pin = &next.consumer;
        assert!(owed(tx, &old).is_err());
        let unpaid = owed(tx, pin)?.unwrap();
        assert!(unpaid.primer);
        let recorded = unpaid.seed.recorded().unwrap();
        assert!(!recorded.witnessed(), "synthetic states have no local run");
        assert_eq!(recorded.header["testFileCounts"]["current"], 2);
        assert_eq!(recorded.header["groupTiers"][0]["current"], 1);
        assert_eq!(recorded.header["slowTier"]["currentAt"], 7);
        assert_eq!(recorded.known.len(), 21);
        assert!(
            recorded
                .known
                .iter()
                .all(|f| f.validity == Validity::Current)
        );
        assert!(recorded.origins.contains(&Some(Source::Inherited {
            worktree_id: "peer".into(),
            commit: Some("commit".into())
        })));
        assert!(recorded.origins.contains(&Some(Source::Imported {
            import_id: "ci".into(),
            commit: None
        })));
        assert!(
            unpaid
                .seed
                .known
                .iter()
                .all(|f| f.validity == Validity::Stale)
        );
        assert_eq!(
            ext.status(tx, pin, None)?.header.counts.unwrap().current,
            0.
        );
        assert!(apply(tx, &[unpaid.clear])?);
        forget(tx, pin)?;
        assert!(owed(tx, pin)?.is_none());
        assert!(pin.repeat_owed(tx, &facts)?.is_none());
        marks(tx, pin, &group, slow)?;

        let other = Key::new(&id, "stop", "main")?;
        let (facts, seed) = ext.read(tx, &other, Harness::ClaudeCode)?;
        let stop = opened(open_at_stop(tx, &other, &facts)?.unwrap());
        let captured = seed.capture_at_stop(tx, &stop)?;
        assert_eq!(captured.recorded().unwrap().known.len(), 21);
        marks(tx, &stop.consumer, &group, slow)?;
        assert!(owed(tx, &stop.consumer)?.is_none());
        assert_eq!(
            tx.query_row(
                "SELECT count(*) FROM meta WHERE key LIKE 'dev.hook-seed:%'",
                [],
                |r| r.get::<_, i64>(0)
            )?,
            0
        );

        tx.execute("UPDATE known_states SET validity='stale'", [])?;
        let tell = || {
            ext.delivery(
                tx,
                pin,
                &ext.status(tx, pin, None)?,
                None,
                &Display {
                    zone: &UTC,
                    command: &"sq".into(),
                },
                (
                    Event::Prompt,
                    Report {
                        transitions: true,
                        ..Default::default()
                    },
                ),
            )
        };
        let first = tell()?;
        assert!(first.news().slow_changed);
        assert_eq!(first.news().groups_changed.len(), 1);
        assert_eq!(first.news().groups_changed[0].as_str(), Some(name.as_str()));
        assert!(apply(tx, &first.held)?);
        marks(
            tx,
            pin,
            &format!(r#"[["{name}","not run"]]"#),
            "[1,0,0,1,null,null]",
        )?;
        let second = tell()?;
        assert!(!second.news().slow_changed && second.news().groups_changed.is_empty());
        Ok(())
    });
    w.close().unwrap();
}

#[test]
fn one_mib_is_inclusive_on_save_and_load_and_legacy_does_not_invent_a_match() {
    const MAX: usize = 1 << 20;
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let ext = inputs(&s, &e, 10);
    let root = e.root().to_str().unwrap().to_string();
    write(&w, move |tx| {
        let id = populated(tx, &root)?;
        let key = Key::new(&id, "s", "main")?;
        let save = |bytes| {
            tx.execute(
                "UPDATE known_states SET summary=? WHERE check_id=1",
                ["x".repeat(bytes)],
            )?;
            let (facts, seed) = ext.read(tx, &key, Harness::Codex)?;
            let opened = open(tx, &key, &Origin::Start { source: None }, &facts)?;
            seed.save(tx, &opened)?;
            Ok(opened.consumer)
        };
        let size = || {
            tx.query_row(
                "SELECT length(CAST(value AS BLOB)) FROM meta WHERE key LIKE 'dev.hook-seed:%'",
                [],
                |r| r.get::<_, u32>(0).map(|size| size as usize),
            )
        };
        tx.execute_batch("SAVEPOINT probe")?;
        save(1)?;
        let room = MAX - size()? + 1;
        tx.execute_batch("ROLLBACK TO probe")?;
        assert!(matches!(save(room + 1), Err(rusqlite::Error::InvalidQuery)));
        assert!(matches!(size(), Err(rusqlite::Error::QueryReturnedNoRows)));
        tx.execute_batch("ROLLBACK TO probe; RELEASE probe")?;
        let pin = save(room)?;
        assert_eq!(size()?, MAX);
        assert_eq!(
            owed(tx, &pin)?
                .unwrap()
                .seed
                .recorded()
                .unwrap()
                .known
                .len(),
            21
        );
        tx.execute(
            "UPDATE meta SET value=value||' ' WHERE key LIKE 'dev.hook-seed:%'",
            [],
        )?;
        assert!(owed(tx, &pin).is_err());
        tx.execute("UPDATE meta SET value=json_remove(json_set(value,'$.data.v',1),'$.data.recorded','$.data.origins','$.data.witness') WHERE key LIKE 'dev.hook-seed:%'",[])?;
        let saved = owed(tx, &pin)?.unwrap().seed;
        assert!(saved.recorded().is_none());
        assert!(saved.known.iter().all(|f| f.validity == Validity::Stale));
        Ok(())
    });
    w.close().unwrap();
}
