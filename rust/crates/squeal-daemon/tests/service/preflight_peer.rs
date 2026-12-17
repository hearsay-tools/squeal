use super::*;

fn peer(configure: impl FnOnce(&mut Settings), test: impl FnOnce(&Service, &Settings)) {
    let (_tmp, scratch, mut s) = fixture();
    configure(&mut s);
    let guard = ServerGuard::acquire(&scratch).unwrap();
    let writers = Writers::open(&scratch).unwrap();
    let temp = s.root.parent().unwrap().join("owners");
    fs::DirBuilder::new().mode(0o700).create(&temp).unwrap();
    let service = Service::new(
        &scratch,
        guard.incarnation(),
        temp,
        &writers,
        allocator::controls().unwrap(),
        crate::service::QUIET_AFTER,
    )
    .unwrap();
    test(&service, &s);
    service.registry.lock().unwrap().stop();
    repo::wait(|| {
        service.tick(Instant::now());
        service.registry.lock().unwrap().drained()
    });
    writers.close().unwrap();
}
fn eligible(service: &Service, s: &Settings, launch: Launch) -> Result<bool> {
    let mut answer = None;
    let by = launch.0.end;
    if let Some(id) = launch.engine().map(str::to_owned) {
        service.event(&s.root, &id, &tool(), by, |ctx, _| {
            answer = Some(launch.eligible(ctx)?);
            Ok(squeal_hooks::Reply::Miss)
        })?;
    } else {
        HistoryAccess(service).admit(s, &tool(), HistoryRequest::Prepare(None), by, |h| {
            answer = Some(launch.eligible(h.call()?)?);
            Ok(squeal_json::object! {})
        })?;
    }
    Ok(answer.unwrap())
}
#[test]
fn legacy_only_changes_inactive_literal_root_and_live_engine_skips_git() {
    peer(
        |_| {},
        |service, s| {
            let main = &service.writers[0];
            let launch = || service.preflight(s, &tool(), None, end()).unwrap();
            legacy(main, s, UNTIL);
            assert_eq!(eligible(service, s, launch()), Ok(false));
            assert_eq!(stored(&service.scratch, s).as_deref(), Some(UNTIL));
            legacy(main, s, OLD);
            assert_eq!(eligible(service, s, launch()), Ok(true));
            assert!(stored(&service.scratch, s).is_none());
            let stale = launch();
            let id = service.register(s.clone(), None, end()).unwrap();
            legacy(main, s, OLD);
            let live = service
                .preflight(s, &tool(), id["registration"].as_str(), end())
                .unwrap();
            assert_eq!(live.engine(), id["registration"].as_str());
            assert_eq!(eligible(service, s, live), Ok(false));
            assert_eq!(stored(&service.scratch, s).as_deref(), Some(OLD));
            let mut alias = s.clone();
            alias.home.push(".");
            assert!(matches!(
                service.preflight(&alias, &tool(), id["registration"].as_str(), end()),
                Err(Refusal::Conflict)
            ));
            service
                .unregister(&s.root, id["registration"].as_str().unwrap(), end())
                .unwrap();
            assert_eq!(eligible(service, s, stale), Err(Refusal::Conflict));
        },
    );
}
#[test]
fn departed_engine_during_git_does_not_restore_absence_authority() {
    peer(wrapper, |service, s| {
        legacy(&service.writers[0], s, OLD);
        thread::scope(|scope| {
            let call = scope.spawn(|| service.preflight(s, &tool(), None, end()));
            during_git(s, || {
                let mut live = s.clone();
                live.git = "/usr/bin/git".into();
                let id = service.register(live, None, end()).unwrap();
                service
                    .unregister(&s.root, id["registration"].as_str().unwrap(), end())
                    .unwrap();
            });
            assert!(matches!(call.join().unwrap(), Err(Refusal::Conflict)));
        });
        assert_eq!(stored(&service.scratch, s).as_deref(), Some(OLD));
    });
}

#[test]
fn fresh_skips_launch_and_changed_stale_evidence_invalidates_even_an_open_decision() {
    peer(
        |_| {},
        |service, s| {
            let main = &service.writers[0];
            let root = s.root.to_str().unwrap().to_owned();
            let socket = service
                .scratch
                .socket()
                .unwrap()
                .to_str()
                .unwrap()
                .to_owned();
            let beat = now().unwrap();
            write(main, move |tx| {
                crate::ledger::register(tx, &root, &format!("{root}/.git"), true, 1)?;
                tx.execute("UPDATE worktrees SET daemon_socket=?,daemon_version='1',daemon_started_at=2,daemon_heartbeat_at=?,daemon_heartbeat_interval_ms=5000", (&socket,beat))?;
                Ok(())
            });
            let launch = || service.preflight(s, &tool(), None, end()).unwrap();
            let fresh = launch();
            assert!(matches!(&fresh.1,Source::Peer(_,e) if e.decision()==Decision::Fresh));
            assert_eq!(eligible(service, s, fresh), Ok(false));
            let heartbeat = |at: i64| {
                write(main, move |tx| {
                    tx.execute("UPDATE worktrees SET daemon_heartbeat_at=?", [at])
                        .map(drop)
                })
            };
            heartbeat(6);
            legacy(main, s, OLD);
            assert_eq!(eligible(service, s, launch()), Ok(true));
            let open = launch();
            heartbeat(7);
            assert!(eligible(service, s, open).is_err());
            let open = launch();
            let stop = mark(&service.scratch, s, UNTIL);
            assert!(eligible(service, s, open).is_err());
            let stopped = launch();
            mark(&service.scratch, s, UNTIL);
            assert!(eligible(service, s, stopped).is_err());
            fs::remove_file(stop).unwrap();
        },
    );
}

#[test]
fn lost_stop_during_git_is_not_launch_permission() {
    peer(wrapper, |service, s| {
        legacy(&service.writers[0], s, OLD);
        thread::scope(|scope| {
            let call = scope.spawn(|| service.preflight(s, &tool(), None, end()));
            during_git(s, || {
                write(&service.writers[0], |tx| {
                    tx.execute("DELETE FROM meta WHERE key LIKE 'daemon-stopped:%'", [])
                        .map(drop)
                })
            });
            assert!(call.join().unwrap().is_err());
        });
    });
}

#[test]
fn rollback_ambiguous_and_lost_compare_are_never_replayed_or_accepted() {
    // TEMP triggers are local to the test writer connection; no D5 schema change.
    for (failure, ambiguous) in [
        ("ABORT,'abort'", false),
        ("ROLLBACK,'lost'", true),
        ("IGNORE", false),
    ] {
        peer(
            |_| {},
            |service, s| {
                let main = &service.writers[0];
                legacy(main, s, OLD);
                write(main, move |tx| {
                    tx.execute_batch(&format!("CREATE TEMP TRIGGER fail BEFORE DELETE ON main.meta BEGIN SELECT RAISE({failure}); END;"))
                });
                let before = main.stats();
                assert!(service.preflight(s, &tool(), None, end()).is_err());
                let after = main.stats();
                assert_eq!(after.ambiguous - before.ambiguous, u64::from(ambiguous));
                let fences = u64::from(failure != "IGNORE");
                assert_eq!(after.fences - before.fences, fences);
                assert_eq!(after.submitted - before.submitted, 1 + fences);
                assert_eq!(stored(&service.scratch, s).as_deref(), Some(OLD));
            },
        );
    }
}

#[test]
fn failed_print_holds_without_a_main_write() {
    peer(
        |s| s.git = "/usr/bin/false".into(),
        |service, s| {
            let main = &service.writers[0];
            legacy(main, s, OLD);
            let before = main.stats().submitted;
            let launch = service.preflight(s, &tool(), None, end()).unwrap();
            assert_eq!(eligible(service, s, launch), Ok(false));
            assert_eq!(before, main.stats().submitted);
            assert_eq!(stored(&service.scratch, s).as_deref(), Some(OLD));
        },
    );
}

#[test]
fn start_reservation_and_legacy_compare_cannot_cross() {
    peer(
        |_| {},
        |service, s| {
            let main = &service.writers[0];
            legacy(main, s, OLD);
            // Use the test writer stall from service faults to force a queued
            // ticket to lose its compare. No production waits under SQL.
            let (ready, entered) = std::sync::mpsc::channel();
            let (go, release) = std::sync::mpsc::channel();
            let key = format!("daemon-stopped:{}", id(s));
            let job = Job::new("stall", Priority::Edit, move |tx| {
                ready.send(()).unwrap();
                release.recv_timeout(Duration::from_secs(8)).unwrap();
                tx.execute("DELETE FROM meta WHERE key=?", [&key])
            });
            let mut ticket = main.submit(job).unwrap();
            entered.recv_timeout(Duration::from_secs(3)).unwrap();
            thread::scope(|scope| {
                let call = scope.spawn(|| service.preflight(s, &tool(), None, end()));
                repo::wait(|| main.stats().depth == 1);
                let attempted = service.register(s.clone(), None, end());
                go.send(()).unwrap();
                assert_eq!(attempted, Err(Refusal::Busy));
                assert!(call.join().unwrap().is_err());
            });
            assert!(matches!(ticket.poll(), Some(Completion::Committed(1))));
            assert_eq!(stored(&service.scratch, s), None);
            assert!(!service.registry.lock().unwrap().changing);
        },
    );
}

#[test]
fn replacing_a_linked_root_even_with_the_same_git_pointer_invalidates_the_decision() {
    peer(
        |s| {
            repo::git(&s.root, &["worktree", "add", "-q", "--detach", "../linked"]);
            s.root = s.root.parent().unwrap().join("linked");
        },
        |service, s| {
            let launch = service.preflight(s, &tool(), None, end()).unwrap();
            let old = s.root.with_extension("old");
            fs::rename(&s.root, &old).unwrap();
            fs::DirBuilder::new().mode(0o700).create(&s.root).unwrap();
            fs::copy(old.join(".git"), s.root.join(".git")).unwrap();
            service.scratch.validate_root(&s.root).unwrap();
            assert_eq!(eligible(service, s, launch), Err(Refusal::Conflict));
        },
    );
}

#[test]
fn preflight_after_retirement_never_runs_git_or_clears_a_stop() {
    use crate::socket::{Request, native::Operation};
    peer(
        |_| {},
        |service, s| {
            let reg = service.register(s.clone(), None, end()).unwrap();
            let id = reg["registration"].as_str().unwrap();
            service.unregister(&s.root, id, end()).unwrap();
            let mut settings = s.clone();
            wrapper(&mut settings);
            let base = s.root.parent().unwrap();
            fs::write(base.join("released"), "").unwrap();
            legacy(&service.writers[0], s, OLD);
            let result = service.dispatch(
                Request::Native {
                    settings,
                    op: Operation::EnginePreflight(id.into()),
                    hook: tool(),
                },
                end(),
            );
            assert_eq!(result, Err(Refusal::NotRegistered));
            assert!(!base.join("entered").exists());
            assert_eq!(stored(&service.scratch, s).as_deref(), Some(OLD));
        },
    );
}
