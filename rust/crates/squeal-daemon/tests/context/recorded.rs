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
            "INSERT INTO main.test_file_keys VALUES(?,'app',?,'K',7,NULL)",
            [id.as_str(), name],
        )?;
        for i in 0..n {
            tx.execute("INSERT INTO checks(kind,project,test_path,full_name,templated,first_seen_at) VALUES('test','app',?,?,0,1)", (name,format!("case{i}")))?;
            let outcome = if n == 1 { "pass" } else { "fail" };
            tx.execute("INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,summary,origin_kind) VALUES(?,last_insert_rowid(),?,'current',7,?,'own')", (&id,outcome,"x".repeat(300)))?;
        }
    }
    tx.execute_batch("UPDATE main.known_states SET origin_kind='inherited',origin_worktree='peer',origin_commit='commit' WHERE check_id=1;
        UPDATE main.known_states SET origin_kind=NULL,origin_worktree='import:ci' WHERE check_id=2;")?;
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

        tx.execute("UPDATE main.known_states SET validity='stale'", [])?;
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

/// 032-665: 1 MiB was reached at 1,700 short failures, and a session whose
/// record was refused heard nothing for as long as they lasted.
#[test]
fn a_start_beside_any_number_of_failures_is_recorded_with_their_exact_count() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let ext = inputs(&s, &e, 10);
    let root = e.root().to_str().unwrap().to_string();
    write(&w, move |tx| {
        let id = populated(tx, &root)?;
        let key = Key::new(&id, "s", "main")?;
        for (n, name) in [(3_000, 20), (400, 4_096)] {
            tx.execute_batch("SAVEPOINT many")?;
            tx.execute(
                "WITH RECURSIVE n(i) AS (SELECT 1000 UNION ALL SELECT i+1 FROM n WHERE i<999+?1)
                INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at)
                SELECT i,'test','app','x.test.mjs',substr('n'||i||?2,1,?3),0,1 FROM n",
                (n as i64, "x".repeat(name), name as i64),
            )?;
            tx.execute(
                "INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at,summary,origin_kind)
                SELECT ?1,id,'fail',iif(id%2,'current','stale'),7,?2,'own' FROM checks WHERE id>=1000",
                (&id, "é".repeat(300)),
            )?;
            let (facts, seed) = ext.read(tx, &key, Harness::Codex)?;
            let opened = open(tx, &key, &Origin::Start { source: None }, &facts)?;
            seed.save(tx, &opened)?;
            let size: i64 = tx.query_row(
                "SELECT length(CAST(value AS BLOB)) FROM meta WHERE key LIKE 'dev.hook-seed:%'",
                [],
                |r| r.get(0),
            )?;
            assert!(size < 400_000, "{n} of {name}: {size}");
            let saved = owed(tx, &opened.consumer)?.unwrap().seed;
            let recorded = saved.recorded().unwrap();
            for (known, more) in [(&saved.known, saved.more), (&recorded.known, recorded.more)] {
                assert!((20..=200).contains(&known.len()), "{}", known.len());
                assert_eq!(known.len() + more.total(), n + 21);
            }
            assert_eq!(recorded.origins.len(), recorded.known.len());
            let display = Display {
                zone: &UTC,
                command: &"sq".into(),
            };
            let text =
                saved.render_complete(&display, None, None, squeal_hooks::header::MESSAGE_CAP);
            let text = text.unwrap();
            let text = text.as_str().unwrap();
            let all = format!("{} stale (not counted until a rerun fails)", n + 21);
            assert!(
                text.contains(&all) && text.contains("Not shown: "),
                "{text}"
            );
            tx.execute_batch("ROLLBACK TO many; RELEASE many")?;
        }
        Ok(())
    });
    w.close().unwrap();
}

/// A checkout can change every file, and a configuration can have any number
/// of groups. Both are twice in the record of a start.
#[test]
fn long_lists_of_the_header_are_counted_in_the_record_of_a_start() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let groups: Vec<_> = (0..400)
        .map(|i| {
            let name = format!("group-{i}-{}", "g".repeat(200));
            format!(
                r#"{{"name":"{name}","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"manual"}}"#
            )
        })
        .collect();
    let settings: Vec<_> = (0..400)
        .map(|i| format!(r#""setting-{i}-{}":1"#, "s".repeat(100)))
        .collect();
    let config = format!(
        r#"{{"nodeTest":[{{"name":"app","include":["**/*.test.mjs"]}}],"checks":[{}],{}}}"#,
        groups.join(","),
        settings.join(",")
    );
    fs::write(tmp.path().join("squeal.config.json"), config).unwrap();
    let w = Writers::open(&s).unwrap();
    let ext = inputs(&s, &e, 10);
    let root = e.root().to_str().unwrap().to_string();
    write(&w, move |tx| {
        let id = populated(tx, &root)?;
        tx.execute(
            "WITH RECURSIVE n(i) AS (SELECT 0 UNION ALL SELECT i+1 FROM n WHERE i<9999)
            UPDATE revisions SET changes=(SELECT json_group_array(json_object(
                'path',printf('src/a/long/directory/name/file-%05d.ts',i),
                'newHash','h','ignored',json(iif(i%2,'true','false')))) FROM n)",
            [],
        )?;
        let key = Key::new(&id, "s", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::Codex)?;
        let opened = open(tx, &key, &Origin::Start { source: None }, &facts)?;
        seed.save(tx, &opened)?;
        let saved = owed(tx, &opened.consumer)?.unwrap().seed;
        let display = Display {
            zone: &UTC,
            command: &"sq".into(),
        };
        let text = saved.render_complete(&display, None, None, squeal_hooks::header::MESSAGE_CAP);
        let text = text.unwrap();
        let text = text.as_str().unwrap();
        let file = "src/a/long/directory/name/file-0000";
        let changed =
            format!("(changed {file}0.ts, git-ignored {file}1.ts, {file}2.ts and 9997 more)");
        assert!(text.contains(&changed), "{text}");
        assert!(text.contains("21 stale"), "{text}");
        let left = "Not shown, too long: 1 part of this status. `sq status` shows all of it.";
        assert_eq!(text.matches(left).count(), 1, "{text}");
        let left = "Not shown, too long: 400 ignored settings of squeal.config.json.";
        assert_eq!(text.matches(left).count(), 1, "{text}");
        Ok(())
    });
    w.close().unwrap();
}

#[test]
fn a_record_over_one_mib_is_not_read_and_legacy_does_not_invent_a_match() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let ext = inputs(&s, &e, 10);
    let root = e.root().to_str().unwrap().to_string();
    write(&w, move |tx| {
        let id = populated(tx, &root)?;
        let key = Key::new(&id, "s", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::Codex)?;
        let opened = open(tx, &key, &Origin::Start { source: None }, &facts)?;
        seed.save(tx, &opened)?;
        let pin = opened.consumer;
        let pad = |bytes: i64| {
            tx.execute(
                "UPDATE meta SET value=rtrim(value)||printf('%*s',?-length(CAST(rtrim(value) AS BLOB)),'')
                WHERE key LIKE 'dev.hook-seed:%'",
                [bytes],
            )
        };
        pad(1 << 20)?;
        let known = owed(tx, &pin)?.unwrap().seed;
        assert_eq!(known.recorded().unwrap().known.len(), 21);
        pad((1 << 20) + 1)?;
        assert!(owed(tx, &pin).is_err());
        tx.execute("UPDATE meta SET value=json_remove(json_set(value,'$.data.v',1),'$.data.recorded','$.data.origins','$.data.witness') WHERE key LIKE 'dev.hook-seed:%'",[])?;
        let saved = owed(tx, &pin)?.unwrap().seed;
        assert!(saved.recorded().is_none());
        assert!(saved.known.iter().all(|f| f.validity == Validity::Stale));
        Ok(())
    });
    w.close().unwrap();
}
