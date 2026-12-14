use super::*;

fn assert_sides(scratch: &Scratch, pin: &Pin, present: bool) {
    let c = pin.key().identity();
    let slot = format!(
        "dev-surface:{}:{}:{}",
        c.worktree_id, c.session_id, c.agent_id
    );
    for side in [StoreKind::Code, StoreKind::Lint] {
        writer::snapshot(scratch, side, |tx| {
            let row: Option<String> = tx.query_row(
                "SELECT (SELECT value FROM meta WHERE key=?)",
                [&slot],
                |r| r.get(0),
            )?;
            assert_eq!(row.is_some(), present);
            if let Some(value) = row {
                assert_eq!(
                    squeal_json::parse(&value).unwrap()[2],
                    pin.generation().0.as_str()
                );
            }
            Ok(())
        })
        .unwrap();
    }
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        for prefix in ["dev.lifecycle-lines:", "header:"] {
            let exists: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM meta WHERE key=?)",
                [format!("{prefix}{}", pin.generation().0)],
                |r| r.get(0),
            )?;
            assert_eq!(exists, present);
        }
        assert_eq!(pin.current(tx)?, present);
        Ok(())
    })
    .unwrap();
}

#[test]
fn compact_keeps_child_resume_sweeps_and_offline_end_needs_no_engine() {
    if crate::isolate_handoff() {
        return;
    }
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    git(
        &root,
        &[
            "-c",
            "user.name=fixture",
            "-c",
            "user.email=a@example.invalid",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "fixture",
        ],
    );
    git(&root, &["worktree", "add", "-q", "--detach", "linked"]);
    let linked = root.join("linked");
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let open = |path: &Path, hook: &Hook<Lifecycle>| {
        owner
            .open(
                path,
                Open::Request(hook),
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
            .unwrap()
            .opened
    };
    let main = open(&root, &start("startup")).consumer;
    let child = Hook {
        agent: "sub".into(),
        ..start("startup")
    };
    let original = open(&linked, &child).consumer;
    let peer = open(
        &root,
        &Hook {
            session: "peer".into(),
            ..start("startup")
        },
    )
    .consumer;
    let kept = open(&root, &start("compact"));
    assert!(kept.kept && kept.consumer == main);
    assert_sides(&scratch, &original, true);
    let resumed = open(&root, &start("resume"));
    assert!(resumed.removed == [original.clone()]);
    assert_sides(&scratch, &original, false);
    assert_sides(&scratch, &resumed.consumer, true);
    let newer = open(&linked, &child).consumer;
    let end = |pin: &Pin| Hook {
        action: Lifecycle::EndSession {
            generation: Some(pin.generation().clone()),
        },
        ..start("startup")
    };
    assert!(matches!(
        owner.end(&root, &end(&main), 80, &mut lifecycle::Offline, deadline()),
        Err(Refusal::Conflict)
    ));
    assert_sides(&scratch, &newer, true);
    writers.close().unwrap();
    drop(guard);
    let result = lifecycle::call(
        &scratch,
        &root,
        end(&resumed.consumer),
        deadline(),
        forget,
        |owner, root, hook, by| {
            let removed = owner.end(&root, &hook, 81, &mut lifecycle::Offline, by)?;
            assert_eq!(removed.len(), 2);
            Ok(LifecycleReply::Ended(1))
        },
    );
    assert!(matches!(result, Ok(Ok(LifecycleReply::Ended(1)))));
    assert!(!scratch.socket().unwrap().exists());
    let _guard = owner::acquire(&scratch);
    assert_sides(&scratch, &newer, false);
    assert_sides(&scratch, &resumed.consumer, false);
    assert_sides(&scratch, &peer, true);
}

#[test]
fn same_ms_generation_fences_expiry_and_stop_does_not_owe_a_header() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let open = |op| {
        owner
            .open(
                &root,
                op,
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
            .unwrap()
            .opened
            .consumer
    };
    let request = start("startup");
    let old = open(Open::Request(&request));
    let new = open(Open::Request(&request));
    assert!(old != new && old.registered_at() == new.registered_at());
    let expire = |pin: &Pin, at| {
        owner
            .expire(
                &root,
                pin,
                at,
                consumers::Cleanup::default(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
    };
    assert!(!expire(&old, 43_200_078));
    assert!(!expire(&new, 43_200_077));
    assert_sides(&scratch, &new, true);
    assert!(expire(&new, 43_200_078));
    assert_sides(&scratch, &new, false);
    let missing = key(&root, "s", "main");
    let stop = open(Open::AtStop(&missing));
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        assert_eq!(stop.read(tx, Slot::RegistrationOwed)?.primer(), None);
        assert!(stop.turn(tx)?.idle.is_none());
        Ok(())
    })
    .unwrap();
    assert_sides(&scratch, &stop, true);
    writers.close().unwrap();
}

#[test]
fn one_bad_side_does_not_skip_the_other_cleanup_or_hide_the_failure() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let pin = owner
        .open(
            &root,
            Open::Request(&start("startup")),
            Header,
            sides(),
            &mut lifecycle::Offline,
            deadline(),
        )
        .unwrap()
        .unwrap()
        .opened
        .consumer;
    write(&writers, StoreKind::Code, |tx| {
        tx.execute(
            "UPDATE meta SET value='invalid' WHERE key LIKE 'dev-surface:%'",
            [],
        )?;
        Ok(())
    });
    let end = Hook {
        action: Lifecycle::EndSession {
            generation: Some(pin.generation().clone()),
        },
        ..start("startup")
    };
    assert!(matches!(
        owner.end(&root, &end, 99, &mut lifecycle::Offline, deadline()),
        Err(Refusal::Failed)
    ));
    writer::snapshot(&scratch, StoreKind::Lint, |tx| {
        let count: i64 = tx.query_row(
            "SELECT count(*) FROM meta WHERE key LIKE 'dev-surface:%'",
            [],
            |r| r.get(0),
        )?;
        assert_eq!(count, 0);
        Ok(())
    })
    .unwrap();
    writers.close().unwrap();
}

#[test]
fn offline_cross_harness_end_or_keep_cannot_take_a_child() {
    if crate::isolate_handoff() {
        return;
    }
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let child = Hook {
        agent: "child".into(),
        ..start("startup")
    };
    let pin = owner
        .open(
            &root,
            Open::Request(&child),
            Header,
            sides(),
            &mut lifecycle::Offline,
            deadline(),
        )
        .unwrap()
        .unwrap()
        .opened
        .consumer;
    writers.close().unwrap();
    drop(guard);
    for hook in [
        Hook {
            harness: Harness::Codex,
            action: Lifecycle::Open {
                process: None,
                origin: Origin::InTurn { primed: true },
            },
            ..child.clone()
        },
        Hook {
            harness: Harness::Codex,
            action: Lifecycle::EndSession { generation: None },
            ..start("startup")
        },
    ] {
        let result = lifecycle::call(
            &scratch,
            &root,
            hook,
            deadline(),
            forget,
            |owner, root, hook, by| {
                match hook.action {
                    Lifecycle::Open { .. } => {
                        owner.open(
                            &root,
                            Open::Request(&hook),
                            Header,
                            sides(),
                            &mut lifecycle::Offline,
                            by,
                        )?;
                    }
                    _ => {
                        owner.end(&root, &hook, 81, &mut lifecycle::Offline, by)?;
                    }
                }
                Ok(LifecycleReply::Miss)
            },
        );
        assert!(matches!(result, Ok(Err(Refusal::Conflict))));
        assert_sides(&scratch, &pin, true);
    }
}

#[test]
fn exact_child_departure_preserves_main_and_rejects_replaced_or_foreign_pin() {
    let (tmp, scratch) = fixture();
    let root = tmp.path().canonicalize().unwrap();
    let _guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let owner = Owner::new(&scratch, &writers, forget);
    let open = |agent: &str| {
        owner
            .open(
                &root,
                Open::Request(&Hook {
                    agent: agent.into(),
                    ..start("startup")
                }),
                Header,
                sides(),
                &mut lifecycle::Offline,
                deadline(),
            )
            .unwrap()
            .unwrap()
            .opened
            .consumer
    };
    let main = open("main");
    let first = open("child");
    let next = open("child");
    let end = |pin, harness| {
        owner.end_child(&root, pin, harness, 80, &mut lifecycle::Offline, deadline())
    };
    assert_eq!(end(&main, Harness::ClaudeCode), Err(Refusal::Invalid));
    assert_eq!(end(&first, Harness::ClaudeCode), Err(Refusal::Conflict));
    assert_eq!(end(&next, Harness::Codex), Err(Refusal::Conflict));
    assert_sides(&scratch, &next, true);
    end(&next, Harness::ClaudeCode).unwrap();
    assert_sides(&scratch, &next, false);
    assert_sides(&scratch, &main, true);
    writers.close().unwrap();
}
