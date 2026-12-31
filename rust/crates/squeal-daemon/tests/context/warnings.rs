use super::*;
#[test]
fn edit_warning_needs_existence_and_every_closure_but_down_needs_neither() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        tx.execute(r#"INSERT INTO revisions VALUES(?,1,4,NULL,0,'watch','[{"path":"x.ts"},{"path":"other.ts"},{"path":"gone.ts"}]')"#,[&id])?;
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES(?,'app','x.ts','K',1,NULL)",
            [&id],
        )?;
        Ok(())
    });
    let down = inputs(&s, &e, 5);
    let (warning, patch) = snapshot(&s, StoreKind::Main, |tx| {
        down.warning(
            tx,
            &pin,
            &down.status(tx, &pin, None)?,
            None,
            display().command,
            false,
        )
    })
    .unwrap();
    assert!(
        warning
            .line
            .unwrap()
            .as_str()
            .unwrap()
            .starts_with("Not validated:")
    );
    assert!(patch.is_none());
    for path in ["x.ts", "other.ts"] {
        fs::write(tmp.path().join(path), "test").unwrap();
    }
    let ext = live(&s, &e, 6);
    let existing = ext
        .existing(&s, &pin, Instant::now() + Duration::from_secs(3))
        .unwrap();
    let read = |closure, key: &str| {
        let fresh = snapshot_data(
            ext.worktree(),
            vec![squeal_daemon::registration::evidence::File {
                project: "app".into(),
                path: "x.ts".into(),
                key: key.into(),
                keyed: true,
                ..Default::default()
            }],
        );
        snapshot(&s, StoreKind::Main, |tx| {
            ext.warning(
                tx,
                &pin,
                &ext.status(tx, &pin, Some(&fresh))?,
                Some((&existing, &[closure])),
                display().command,
                false,
            )
        })
    };
    assert!(read(None, "K").unwrap().0.line.is_none());
    assert!(read(Some(vec![]), "different").is_err());
    let (warning, patch) = read(Some(vec![]), "K").unwrap();
    assert_eq!(
        warning.append_uncovered,
        vec![squeal_json::JsString::from("other.ts")]
    );
    assert!(read(Some(vec![]), "K").unwrap().0.line.is_some());
    let patch = patch.unwrap();
    assert!(write(&w, move |tx| apply(tx, std::slice::from_ref(&patch))));
    assert!(read(Some(vec![]), "K").unwrap().0.line.is_none());
    w.close().unwrap();
}

/// 032-1042: a long session, and a checkout that changes every file.
#[test]
fn no_number_of_changes_ends_a_read() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        let sql = r#"WITH n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<5000)
            INSERT INTO revisions SELECT ?,i,4,NULL,0,'watch','[{"path":"x.ts"}]' FROM n"#;
        tx.execute(sql, [&id])?;
        let sql = r#"WITH n(i) AS (VALUES(1) UNION ALL SELECT i+1 FROM n WHERE i<25000)
            INSERT INTO revisions SELECT ?,5001,4,NULL,0,'watch',json_group_array(json_object(
                'path','a/folder/file-'||i||'.ts','oldHash',NULL,'newHash',printf('%0128d',i))) FROM n"#;
        tx.execute(sql, [&id])?;
        Ok(())
    });
    fs::write(tmp.path().join("x.ts"), "test").unwrap();
    let ext = live(&s, &e, 6);
    let by = Instant::now() + Duration::from_secs(60);
    assert!(ext.existing(&s, &pin, by).is_ok());
    let status = snapshot(&s, StoreKind::Main, |tx| ext.status(tx, &pin, None)).unwrap();
    assert_eq!(status.revision, 5001);
    w.close().unwrap();
}

#[test]
fn a_configured_commit_update_and_merge_start_at_stop_are_held_once() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    fs::write(tmp.path().join("squeal.config.json"),r#"{"checks":[{"name":"browser","runner":"vitest","tests":["test/browser/**"],"at":"manual"}]}"#).unwrap();
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        put(
            tx,
            &format!("merge-hold:{id}"),
            object! {"v"=>1,"since"=>5,"revision"=>1,"count"=>1,"paths"=>array!["x"]},
        )?;
        let tests = object! {"files"=>1,"failures"=>0,"notDetermined"=>0,"running"=>0,"unknown"=>0};
        let report =
            object! {"commit"=>"abcd","revision"=>1,"at"=>5,"updated"=>true,"tests"=>tests};
        put(
            tx,
            &format!("commit-reports:{id}"),
            object! {"seen"=>"abcd","reports"=>array![report]},
        )
    });
    let ext = live(&s, &e, 6);
    let read = || {
        snapshot(&s, StoreKind::Main, |tx| {
            let status = ext.status(tx, &pin, None)?;
            Ok((
                ext.delivery(
                    tx,
                    &pin,
                    &status,
                    None,
                    &display(),
                    (Event::Stop, Report::default()),
                )?,
                status,
            ))
        })
        .unwrap()
    };
    let (stop, status) = read();
    assert!(status.header.group_mark().is_some());
    assert!(stop.speaks && stop.news().commit_changed && stop.silent.is_empty());
    assert_eq!(stop.changes.hold_lines.len(), 1);
    assert_eq!(status.commit.as_ref().unwrap(), "abcd+");
    assert!(write(&w, move |tx| apply(tx, &stop.held)));
    assert!(!read().0.speaks);
    w.close().unwrap();
}
