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
            "INSERT INTO test_file_keys VALUES(?,'app','x.ts','K',1,NULL)",
            [&id],
        )?;
        Ok(())
    });
    let down = inputs(&s, &e, 5);
    let (warning, patch) = snapshot(&s, StoreKind::Main, |tx| {
        down.warning(tx, &pin, None, None, display().command, false)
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
    let file = TestFileRef::new("app", "x.ts");
    let read = |closure, key| {
        let files = [FileProof {
            file: &file,
            key: Some(key),
            pending: None,
            current: &[],
            closure,
            overrunning: false,
        }];
        let fresh = Fresh {
            worktree: ext.worktree(),
            revision: 1,
            refined: true,
            files: &files,
        };
        snapshot(&s, StoreKind::Main, |tx| {
            ext.warning(
                tx,
                &pin,
                Some(&fresh),
                Some(&existing),
                display().command,
                false,
            )
        })
    };
    assert!(read(None, "K").unwrap().0.line.is_none());
    assert!(read(Some(&[]), "different").is_err());
    let (warning, patch) = read(Some(&[]), "K").unwrap();
    assert_eq!(
        warning.append_uncovered,
        vec![squeal_json::JsString::from("other.ts")]
    );
    assert!(read(Some(&[]), "K").unwrap().0.line.is_some());
    let patch = patch.unwrap();
    assert!(write(&w, move |tx| apply(tx, std::slice::from_ref(&patch))));
    assert!(read(Some(&[]), "K").unwrap().0.line.is_none());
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
            ext.delivery(tx, &pin, None, &display(), Event::Stop, Report::default())
        })
        .unwrap()
    };
    let stop = read();
    assert!(stop.status.header.group_mark().is_some());
    assert!(stop.speaks && stop.news().commit_changed && stop.silent.is_empty());
    assert_eq!(stop.changes.hold_lines.len(), 1);
    assert_eq!(stop.status.commit.as_ref().unwrap(), "abcd+");
    assert!(write(&w, move |tx| apply(tx, &stop.held)));
    assert!(!read().speaks);
    w.close().unwrap();
}
