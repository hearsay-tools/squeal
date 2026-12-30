use super::*;
use squeal_daemon::writer::snapshot;
use squeal_hooks::header::{LateKind, Rest};
use squeal_json::{Value, array, object, to_string};
use squeal_presence::DaemonView;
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
            version: Some(squeal_daemon::VERSION.into()),
        },
        VtPattern::Node24_21,
        Instant::now() + Duration::from_secs(3),
    )
    .unwrap()
}
/// 032-768: the wall clock was set back to before the engine's start.
#[test]
fn an_engine_that_started_later_than_now_still_has_its_say() {
    let (tmp, s, _guard) = fixture();
    let w = Writers::open(&s).unwrap();
    live(&s, &env(tmp.path()), 0);
    w.close().unwrap();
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
    edit_lifecycle(false);
}

#[test]
fn native_edit_lifecycle_resolves_from_fresh_results_without_rewriting_marks() {
    edit_lifecycle(true);
}

fn edit_lifecycle(native: bool) {
    lifecycle_owner(native, true);
}

#[test]
fn another_sessions_edit_is_not_own_progress() {
    lifecycle_owner(true, false);
}

fn lifecycle_owner(native: bool, wrote: bool) {
    let (tmp, s, _guard) = fixture();
    let e = env(tmp.path());
    let w = Writers::open(&s).unwrap();
    let pin = startup(&s, &w, &e);
    let owner = pin.clone();
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        if wrote {
            let mut value = owner
                .read(tx, Slot::Edits)?
                .stored()
                .unwrap()
                .as_object()
                .unwrap()
                .clone();
            value.insert("write", array![0, Value::Null]);
            put(tx, &format!("edits:{id}"), object! {"s\nmain"=>value})?;
        }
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
            if native {
                object! {"app\0x"=>array![1,1],"native"=>array![Value::Null,1]}
            } else {
                object! {"app\0x"=>array![1,1]}
            },
        )?;
        put(
            tx,
            &format!("edit-timings:{id}"),
            object! {"tierSize"=>1,"widths"=>object!{},"firsts"=>array![object!{"revision"=>1,"delayMs"=>20}]},
        )
    });
    let read = |at, done: bool, event| {
        use squeal_daemon::registration::evidence::{File, ResultRow, Run};
        use squeal_engine::outcomes::{Check, Outcome, Provenance};
        use squeal_scheduler::Phase;
        let ext = live(&s, &e, at);
        let known = done.then(|| Run {
            key: Some("K".into()),
            run: Provenance {
                worktree: ext.worktree().into(),
                run_id: "R".into(),
                revision: 1,
                commit: None,
                dirty: false,
            },
            recorded_at: 54,
            remote: None,
            checks: vec![ResultRow {
                check: Check::Test("ok".into()),
                outcome: Outcome::Pass,
                fingerprint: None,
            }],
        });
        let fresh = snapshot_data(
            ext.worktree(),
            vec![File {
                project: "app".into(),
                path: "x".into(),
                key: "K".into(),
                keyed: true,
                current: done,
                phase: Some(if done { Phase::Settled } else { Phase::Queued }),
                known,
                ..Default::default()
            }],
        );
        snapshot(&s, StoreKind::Main, |tx| {
            ext.delivery(
                tx,
                &pin,
                &ext.status(tx, &pin, Some(&fresh))?,
                Some(&fresh),
                &display(),
                (event, Report::default()),
            )
        })
        .unwrap()
    };
    let first = read(50, false, Event::Tool);
    if !wrote {
        assert_eq!(first.news().saw_edit, None);
        assert!(first.news().late.is_none());
        let late = read(100_000, false, Event::Tool);
        assert!(late.news().late.is_none());
        assert!(late.news().own.is_none());
        let id = pin.key().identity().worktree_id.clone();
        write(&w, move |tx| {
            tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','ok',0,1)",[])?;
            tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES(?,1,'pass','current')",[&id])?;
            Ok(())
        });
        let done = read(100_000, true, Event::Tool);
        assert!(!done.news().caught_up);
        assert_eq!(done.news().saw_edit, None);
        w.close().unwrap();
        return;
    }
    assert_eq!(first.news().saw_edit, Some(1));
    assert!(first.news().late.is_none());
    assert!(write(&w, move |tx| apply(tx, &first.held)));
    assert_eq!(
        read(51, false, Event::Tool).news().late,
        Some(LateKind::Owed)
    );
    let late = read(52, false, Event::Tool);
    assert_eq!(late.news().late, Some(LateKind::Owed));
    assert!(write(&w, move |tx| apply(tx, &late.held)));
    assert!(!read(53, false, Event::Tool).speaks);
    let id = pin.key().identity().worktree_id.clone();
    write(&w, move |tx| {
        tx.execute("INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','ok',0,1)",[])?;
        tx.execute("INSERT INTO known_states(worktree_id,check_id,outcome,validity) VALUES(?,1,'pass','current')",[&id])?;
        if !native {
            put(
                tx,
                &format!("rekeyed.{id}"),
                object! {"app\0x"=>array![Value::Null,1]},
            )?;
        }
        Ok(())
    });
    // Every silent boundary must leave the caught-up announcement owed.
    // Applying its silent patches models the real hook's accepted no-output path.
    for event in [Event::Prompt, Event::Stop, Event::Idle, Event::Peek] {
        let quiet = read(54, true, event);
        assert!(!quiet.speaks && quiet.held.is_empty());
        assert!(
            quiet.silent.is_empty(),
            "a silent boundary cached an owed closure"
        );
        assert!(write(&w, move |tx| apply(tx, &quiet.silent)));
    }
    let done = read(54, true, Event::Tool);
    assert!(done.news().caught_up);
    assert!(write(&w, move |tx| apply(tx, &done.held)));
    assert!(!read(55, true, Event::Tool).speaks);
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
            ext.delivery(
                tx,
                &pin,
                &ext.status(tx, &pin, None)?,
                None,
                &display(),
                (event, Report::default()),
            )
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
            ext.delivery(
                tx,
                &pin,
                &ext.status(tx, &pin, None)?,
                None,
                &display(),
                (event, Report::default()),
            )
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

#[path = "warnings.rs"]
mod warnings;

#[path = "settings.rs"]
mod settings;

#[path = "runs_again.rs"]
mod runs_again;
