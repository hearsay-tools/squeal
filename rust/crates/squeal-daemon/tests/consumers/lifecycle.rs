use super::*;
use squeal_hooks::Harness;
use squeal_json::object;

fn raw(tx: &Transaction<'_>, name: &str) -> Result<String> {
    tx.query_row(
        "SELECT value FROM meta WHERE key=?",
        [format!("{name}:root")],
        |r| r.get(0),
    )
}
fn rev(tx: &Transaction<'_>, n: i64) -> Result<()> {
    tx.execute(
        "INSERT INTO revisions(worktree_id,number,created_at,dirty,trigger,changes)
         VALUES('root',?,1,1,'watch','[]')",
        [n],
    )?;
    Ok(())
}
#[test]
fn parked_session_keeps_keys_head_edits_and_gap_not_away_scan() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        rev(tx, 1)?;
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES('root','app','x','K',1,NULL)",
            [],
        )?;
        let mut f = facts(10);
        f.head = Some("abc".into());
        f.scanned = Some(7);
        f.liveness = Some(object! {"state"=>"validating","notes"=>squeal_json::array![]});
        let c = open(tx, &main_key(), &start("startup"), &f)?.consumer;
        assert_eq!(
            raw(tx, "liveness-told")?,
            r#"{"session\nmain":{"state":"validating","notes":[]}}"#
        );
        assert_eq!(
            raw(tx, "revision-registered")?,
            r#"{"session\nmain":{"since":1,"gaps":[],"scanned":7,"head":"abc"}}"#
        );
        open(tx, &peer(), &start("startup"), &f)?;
        assert_eq!(
            raw(tx, "registered-keys")?,
            r#"{"snapshots":[{"app\u0000x":"K"}],"slots":{"session\nmain":0,"other\nmain":0}}"#
        );
        rev(tx, 2)?;
        assert!(apply(
            tx,
            &[
                c.patch(tx, Change::Uncovered(vec!["a".into()]))?,
                c.patch(
                    tx,
                    Change::Edits {
                        since: 1,
                        said: true
                    }
                )?
            ]
        )?);
        assert!(c.end(tx, 20)?);
        assert_eq!(
            raw(tx, "revision-registered-left")?,
            r#"{"session\nmain":{"since":1,"gaps":[],"scanned":7,"head":"abc","leftAt":2,"leftTime":20,"said":true,"uncovered":["a"],"editsSince":1}}"#
        );
        rev(tx, 3)?;
        tx.execute("UPDATE main.test_file_keys SET key='K2'", [])?;
        let mut next = facts(30);
        next.head = Some("def".into());
        next.scanned = Some(8);
        let back = open(tx, &main_key(), &start("resume"), &next)?.consumer;
        assert!(!c.end(tx, 31)?);
        assert_eq!(back.read(tx, Slot::RegistrationOwed)?.primer(), Some(false));
        assert_eq!(
            back.read(tx, Slot::Edits)?.stored(),
            Some(&object! {"since"=>1,"said"=>true})
        );
        assert_eq!(
            back.read(tx, Slot::Uncovered)?.stored(),
            Some(&squeal_json::array!["a"])
        );
        assert_eq!(
            back.key().registration(tx)?,
            Some(
                object! {"since"=>1,"gaps"=>squeal_json::array![squeal_json::array![2,3]],"head"=>"abc"}
            )
        );
        assert_eq!(back.keys(tx)?["app\0x"], "K");
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn session_scope_and_owed_primer_survive_writer_restart() {
    let (_tmp, scratch, _guard) = fixture();
    assert!(!has_store(&scratch).unwrap());
    let writers = Writers::open(&scratch).unwrap();
    let c = write(&writers, |tx| {
        rev(tx, 1)?;
        let c = open(tx, &main_key(), &start("resume"), &facts(10))?.consumer;
        open(
            tx,
            &Key::new("linked", "session", "child")?,
            &start("startup"),
            &facts(11),
        )?;
        open(tx, &peer(), &start("startup"), &facts(12))?;
        Ok(c)
    });
    writers.close().unwrap();
    assert!(has_store(&scratch).unwrap());
    squeal_daemon::writer::snapshot(&scratch, StoreKind::Main, |tx| {
        assert_eq!(main_key().registration(tx)?, Some(1.into()));
        assert_eq!(c.read(tx, Slot::RegistrationOwed)?.primer(), Some(false));
        Ok(())
    })
    .unwrap();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, move |tx| {
        let child = Key::new("linked", "session", "child")?;
        assert!(c.current(tx)?);
        assert_eq!(c.read(tx, Slot::RegistrationOwed)?.primer(), Some(false));
        let other = peer().resolve(tx)?.unwrap();
        let held = other.read(tx, Slot::RegistrationOwed)?.clear();
        open(tx, &main_key(), &start("compact"), &facts(13))?;
        assert!(child.resolve(tx)?.is_some());
        let restarted = open(tx, &main_key(), &start("startup"), &facts(14))?;
        assert_eq!(restarted.removed.len(), 1);
        assert!(child.resolve(tx)?.is_none());
        assert!(end_session(tx, &main_key(), Some(c.generation()), 15)?.is_none());
        open(tx, &child, &start("startup"), &facts(16))?;
        assert_eq!(
            end_session(tx, &main_key(), Some(restarted.consumer.generation()), 17)?
                .unwrap()
                .len(),
            2
        );
        assert!(apply(tx, &[held])?);
        assert_eq!(raw(tx, "registration-owed")?, "{}");
        assert!(
            main_key().resolve(tx)?.is_none()
                && child.resolve(tx)?.is_none()
                && other.current(tx)?
        );
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn stop_wait_and_test_denial_are_conditional_and_compaction_keeps_them() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        let c = open(tx, &main_key(), &start("startup"), &facts(10))?.consumer;
        let deny = c.patch(tx, Change::Deny(1))?;
        let wait = c.patch(tx, Change::StopWait(Harness::ClaudeCode))?;
        assert!(apply(tx, &[deny.clone(), wait])?);
        assert!(!apply(
            tx,
            &[c.read(tx, Slot::RegistrationOwed)?.clear(), deny]
        )?);
        open(tx, &main_key(), &start("compact"), &facts(10))?;
        assert!(c.read(tx, Slot::StopWait)?.waits(Harness::ClaudeCode));
        assert_eq!(c.read(tx, Slot::RegistrationOwed)?.primer(), Some(true));
        let d = open(tx, &main_key(), &start("resume"), &facts(10))?.consumer;
        assert!(d.read(tx, Slot::StopWait)?.stored().is_none());
        assert!(d.read(tx, Slot::TestCommandDenied)?.stored().is_none());
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn stopped_owner_can_end_from_the_linked_tree_without_reseeding_or_losing_peer() {
    if crate::isolate_handoff() {
        return;
    }
    use squeal_keys::files::worktree_id;
    let (tmp, scratch, guard) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    git(
        &root,
        &[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.com",
            "commit",
            "--allow-empty",
            "-qm",
            "first",
        ],
    );
    let linked = root.join("linked");
    git(
        &root,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            linked.to_str().unwrap(),
        ],
    );
    scratch.validate_root(&linked).unwrap();
    let r = worktree_id(root.to_str().unwrap());
    let t = worktree_id(linked.to_str().unwrap());
    let main = Key::new(&r, "session", "main").unwrap();
    let child = Key::new(&t, "session", "child").unwrap();
    let peer = Key::new(&r, "other", "main").unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let pins = write(&writers, move |tx| {
        let register = |k: &Key| open(tx, k, &start("startup"), &facts(10)).map(|o| o.consumer);
        Ok([register(&main)?, register(&child)?, register(&peer)?])
    });
    writers.close().unwrap();
    drop(guard);
    let scratch = Scratch::open(&linked).unwrap();
    let _next = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, move |tx| {
        let target = Key::new(&t, "session", "main")?;
        let ended = end_session(tx, &target, None, 11)?.unwrap();
        assert_eq!(ended.len(), 2);
        assert!(!pins[0].current(tx)? && !pins[1].current(tx)? && pins[2].current(tx)?);
        Ok(())
    });
    writers.close().unwrap();
}

#[test]
fn live_reregistration_keeps_first_keys_despite_unnumbered_key_change() {
    let (_tmp, scratch, _guard) = fixture();
    let writers = Writers::open(&scratch).unwrap();
    write(&writers, |tx| {
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES('root','app','x','K',1,NULL)",
            [],
        )?;
        tx.execute(
            "INSERT INTO main.test_file_keys VALUES('root','app',?,?,1,NULL)",
            ["quote\"\n", "\\Z"],
        )?;
        let c = open(tx, &main_key(), &start("startup"), &facts(1))?.consumer;
        tx.execute("UPDATE main.test_file_keys SET key='K2'", [])?;
        let p = open(tx, &peer(), &start("startup"), &facts(2))?.consumer;
        let d = open(tx, &main_key(), &start("resume"), &facts(2))?.consumer;
        assert!(!c.current(tx)?);
        assert_eq!(d.keys(tx)?["app\0x"], "K");
        assert_eq!(d.keys(tx)?["app\0quote\"\n"], "\\Z");
        assert_eq!(p.keys(tx)?["app\0x"], "K2");
        Ok(())
    });
    writers.close().unwrap();
}
