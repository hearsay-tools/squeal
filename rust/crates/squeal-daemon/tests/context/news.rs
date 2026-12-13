use super::*;
use squeal_daemon::writer::snapshot;
use squeal_hooks::header::{LateKind, Rest};
use squeal_json::{Value, array, object, to_string};
use squeal_presence::DaemonView;
use squeal_states::model::{CheckId, Kind, Outcome, Phase, TestFileRef};
fn live(s: &Scratch, e: &WorktreeEnv, at: i64) -> External {
    let h = DaemonView::Alive {
        last_heartbeat_at: at,
        short: None,
        stopping: None,
        late: None,
    };
    External::acquire(
        s,
        e,
        at,
        None,
        Presence {
            header: h.clone(),
            news: h,
            rest: Rest::None,
            edit_down: None,
            started: Some(1),
            scanned: true,
            installed: None,
        },
        Instant::now() + Duration::from_secs(3),
    )
    .unwrap()
}
fn display() -> Display<'static> {
    static COMMAND: std::sync::LazyLock<squeal_json::JsString> =
        std::sync::LazyLock::new(|| "sq".into());
    Display {
        command: &COMMAND,
        zone: &UTC,
    }
}
fn startup(s: &Scratch, w: &Writers, e: &WorktreeEnv) -> Pin {
    let ext = live(s, e, 2);
    let root = e.root().to_str().unwrap().to_string();
    write(w, move |tx| {
        let id = ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
        let key = Key::new(&id, "s", "main")?;
        let (facts, seed) = ext.read(tx, &key, Harness::ClaudeCode)?;
        assert_eq!(facts.scanned, Some(1));
        let opened = open(
            tx,
            &key,
            &Origin::Start {
                source: Some("startup".into()),
            },
            &facts,
        )?;
        seed.save(tx, &opened)?;
        let pin = opened.consumer;
        for source in ["compact", "reload"] {
            let kept = open(
                tx,
                &key,
                &Origin::Start {
                    source: Some(source.into()),
                },
                &facts,
            )?;
            assert!(kept.kept && kept.consumer == pin);
        }
        let o = owed(tx, &pin)?.unwrap();
        assert!(o.primer);
        assert!(apply(tx, &[o.clear])?);
        forget(tx, &pin)?;
        Ok(pin)
    })
}
fn put(tx: &Transaction<'_>, k: &str, v: Value) -> Result<()> {
    tx.execute(
        "INSERT OR REPLACE INTO meta(key,value) VALUES(?,?)",
        (k, to_string(&v)),
    )?;
    Ok(())
}
#[test]
fn first_edit_late_and_caught_up_are_held_and_not_repeated() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        tx.execute(
            "INSERT INTO revisions VALUES(?,1,10,NULL,0,'watch','[{\"path\":\"x.ts\"}]')",
            [&id],
        )?;
        tx.execute(
            "INSERT INTO test_file_keys VALUES(?,'app','x','K',1,NULL)",
            [&id],
        )?;
        put(
            tx,
            &format!("rekeyed.{id}"),
            object! {"app\0x"=>array![1,1]},
        )?;
        put(
            tx,
            &format!("edit-timings:{id}"),
            object! {"tierSize"=>1,"widths"=>object!{},"firsts"=>array![object!{"revision"=>1,"delayMs"=>20}]},
        )
    });
    let file = TestFileRef::new("app", "x");
    let check = CheckId {
        kind: Kind::Test,
        project: "app".into(),
        test_path: "x".into(),
        full_name: Some("ok".into()),
    };
    let current = [CheckProof {
        check: &check,
        outcome: Outcome::Pass,
        fingerprint: None,
        result_key: "K",
    }];
    let read = |at, done: bool| {
        let ext = live(&s, &e, at);
        let files = [FileProof {
            file: &file,
            key: Some("K"),
            pending: (!done).then_some(Phase::Queued),
            current: if done { &current } else { &[] },
            closure: None,
            overrunning: false,
        }];
        let fresh = Fresh {
            worktree: ext.worktree(),
            revision: 1,
            refined: true,
            files: &files,
        };
        snapshot(&s, StoreKind::Main, |tx| {
            ext.delivery(
                tx,
                &pin,
                Some(&fresh),
                &display(),
                Event::Tool,
                Report::default(),
            )
        })
        .unwrap()
    };
    let first = read(50, false);
    assert_eq!(first.news().saw_edit, Some(1));
    assert!(first.news().late.is_none());
    assert!(write(&w, move |tx| apply(tx, &first.held)));
    assert_eq!(read(51, false).news().late, Some(LateKind::Owed));
    let late = read(52, false);
    assert_eq!(late.news().late, Some(LateKind::Owed));
    assert!(write(&w, move |tx| apply(tx, &late.held)));
    assert!(!read(53, false).speaks);
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','ok',0,1)",[])?;
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES(?,1,'pass','current')",[&id])?;
        put(
            tx,
            &format!("rekeyed.{id}"),
            object! {"app\0x"=>array![Value::Null,1]},
        )
    });
    let done = read(54, true);
    assert!(done.news().caught_up);
    assert!(write(&w, move |tx| apply(tx, &done.held)));
    assert!(!read(55, true).speaks);
    w.close().unwrap();
}

#[test]
fn no_groups_acknowledges_commit_silently_without_telling_or_touching_on_idle() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        put(
            tx,
            &format!("commit-reports:{id}"),
            object! {"seen"=>"abc","reports"=>array![object!{"commit"=>"abc","revision"=>1,"at"=>3,"failed"=>"unknown"}]},
        )
    });
    let ext = live(&s, &e, 4);
    let read = |event| {
        snapshot(&s, StoreKind::Main, |tx| {
            ext.delivery(tx, &pin, None, &display(), event, Report::default())
        })
        .unwrap()
    };
    let idle = read(Event::Idle);
    assert!(!idle.contact && idle.silent.is_empty());
    let prompt = read(Event::Prompt);
    assert!(prompt.contact && !prompt.speaks && prompt.held.is_empty());
    assert_eq!(prompt.silent.len(), 1);
    assert!(write(&w, move |tx| apply(tx, &prompt.silent)));
    assert!(read(Event::Tool).silent.is_empty());
    w.close().unwrap();
}

#[test]
fn process_snapshot_is_bound_and_command_hold_needs_tell() {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let id = pin.key().identity().worktree_id.clone();
    let before = live(&s, &e, 4);
    write(&w, move |tx| {
        put(
            tx,
            &format!("command-hold:{id}"),
            object! {"v"=>1,"entries"=>array![object!{"token"=>"t","since"=>5,"until"=>10000,"command"=>"cmd","wrapper"=>Value::Null,"child"=>Value::Null}]},
        )
    });
    assert!(snapshot(&s, StoreKind::Main, |tx| before.status(tx, &pin, None)).is_err());
    let ext = live(&s, &e, 6);
    let read = |event| {
        snapshot(&s, StoreKind::Main, |tx| {
            ext.delivery(tx, &pin, None, &display(), event, Report::default())
        })
        .unwrap()
    };
    let stop = read(Event::Stop);
    assert!(!stop.speaks && stop.held.is_empty());
    assert!(read(Event::Tool).speaks);
    let tool = read(Event::Tool);
    assert_eq!(tool.changes.hold_lines.len(), 1);
    assert!(write(&w, move |tx| apply(tx, &tool.held)));
    assert!(!read(Event::Tool).speaks);
    w.close().unwrap();
}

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
