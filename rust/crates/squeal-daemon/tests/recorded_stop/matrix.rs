use super::*;
use StoreKind::Main;
use squeal_daemon::consumers::Change;
use squeal_presence::{MarkedStart, StartMark};
use squeal_text::daemon::Daemon;

fn slow(s: &Step<'_>) -> &'static str {
    let f = s.facts.as_ref().unwrap();
    let mut slow = s
        .policy
        .unwrap()
        .begin_slow(Harness::Codex, 50, 0)
        .unwrap()
        .unwrap();
    let required = f.required();
    let poll = slow.poll(60, &f.view(None), &required);
    match poll {
        SlowAction::Silent => "silent",
        SlowAction::Pending(_) => "pending",
        SlowAction::TakeTurn(h) if matches!(h.cause, Cause::Failed { .. }) => "failure",
        other => panic!("unexpected action {other:?}"),
    }
}

/// Row 032-448: the same decision revision, never listed, is pending while the daemon is down,
/// not the silence of a listed one.
#[test]
#[ignore = "requires paired Node executables"]
fn an_unlisted_decision_revision_is_pending_not_silent_while_down() {
    let (r, p, c) = recorded_listed(GREEN, false);
    r.handoff(&p, &c);
    r.facts(&c, down(), |s| {
        assert_eq!(slow(&s), "pending");
        assert!(s.status.header.pending, "runnerPartPending");
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn a_pass_closes_even_on_retry_but_does_not_clear_idle_debt_or_prove_an_install() {
    let (r, p, c) = recorded(GREEN);
    r.handoff(&p, &c);
    let rev = r.facts(&c, down(), |s| {
        assert_eq!(slow(&s), "silent");
        let f = s.facts.unwrap();
        assert!(!f.fast.full_at_revision && f.fast.require_full);
        assert_eq!(f.recorded.unwrap().checks.matched, 2);
        s.status.revision
    });
    r.sql(
        Main,
        &format!(
            r#"INSERT INTO checkpoints VALUES
        ('old','@wt',{},'run-all','[]',1,2,'completed'),
        ('all','@wt',{rev},'run-all','[]',1,2,'completed'),
        ('lane','@wt',0,'run-all','[]',1,3,'completed'),
        ('running','@wt',0,'run-all','[]',1,NULL,NULL);
        INSERT INTO meta VALUES('checkpoint-lanes.@wt','{{"lane":"fast"}}');
        UPDATE main.test_file_keys SET pending='queued';"#,
            rev - 1
        ),
    );
    let guard = r.facts(&c, down(), |s| {
        assert_eq!(slow(&s), "silent");
        let f = s.facts.unwrap();
        assert!(f.fast.full_at_revision && !f.fresh);
        assert!(!f.fast.fast_pending && !f.fast.lane_pending);
        assert!(f.end_turn(true, None).owed.contains_key(&FILE.into()));
        assert_eq!(f.recorded.as_ref().unwrap().files.pending, 1);
        let event = squeal_hooks::Event::Stop {
            active: false,
            guarded: false,
        };
        let stop::Entry::Fast(mut fast) = stop::enter(Harness::Codex, &event, true, 0, 50, 1500.)
        else {
            panic!()
        };
        let mut poll = || fast.poll(60, &f.view(None), &f.required(), &f.fast);
        assert_eq!(poll(), stop::FastAction::PrepareNews { register: false });
        assert!(matches!(poll(), stop::FastAction::End(_)));
        s.guard
    });
    r.sql(
        Main,
        "INSERT INTO meta VALUES('awaiting-install.@wt','true')",
    );
    assert!(!r.read(|tx| guard.revalidate(tx)));
    let guard = r.facts(&c, down(), |s| {
        assert!(s.status.header.awaiting && !s.facts.unwrap().fast.full_at_revision);
        s.guard
    });
    r.sql(Main, "DELETE FROM meta WHERE key='awaiting-install.@wt'");
    assert!(!r.read(|tx| guard.revalidate(tx)));
    let guard = r.facts(&c, down(), |s| s.guard);
    r.sql(Main, "DELETE FROM checkpoints WHERE id='all'");
    assert!(!r.read(|tx| guard.revalidate(tx)));
    r.facts(&c, down(), |s| {
        assert!(!s.facts.unwrap().fast.full_at_revision)
    });
    // Same retry in the implicit edit group: do not infer fast pending from the key alone.
    fs::write(r.env.root().join("squeal.config.json"), "{}").unwrap();
    r.facts(&c, down(), |s| assert!(!s.facts.unwrap().fast.fast_pending));
    r.sql(
        Main,
        "UPDATE main.known_states SET validity='pending',pending_phase='queued'",
    );
    r.facts(&c, down(), |s| assert!(s.facts.unwrap().fast.fast_pending));
}

#[test]
#[ignore = "requires paired Node executables"]
fn mixed_file_holds_only_for_its_matching_failure_and_raw_stopped_excuses_only_open_work() {
    let (r, p, c) = recorded(&format!(
        "{RED} test('second',()=>{{throw Error('other')}});"
    ));
    r.handoff(&p, &c);
    let pin = c.clone();
    r.write(move |tx| {
        consumers::apply(
            tx,
            &[pin.patch(
                tx,
                Change::Liveness(squeal_json::object! {"startingSince"=>40}),
            )?],
        )
    });
    r.sql(
        Main,
        "UPDATE main.test_file_keys SET pending='running';
        UPDATE main.known_states SET validity='pending',pending_phase='running'
        WHERE check_id IN (SELECT id FROM checks WHERE full_name='red')",
    );
    for (mark, daemon) in [
        (StartMark::Start, stop::Daemon::Starting),
        (StartMark::Spawn, stop::Daemon::Down),
    ] {
        let presence = Presence::down(Down {
            starting: Some(MarkedStart { since: 45., mark }),
            ..Default::default()
        });
        r.facts(&c, presence, |s| {
            assert_eq!(s.facts.as_ref().unwrap().view(None).daemon, daemon);
            assert_eq!(slow(&s), "pending");
        });
    }
    r.facts(&c, down(), |s| assert_eq!(slow(&s), "pending"));
    r.facts(&c, stopped(), |s| {
        assert_eq!(slow(&s), "failure");
        let f = s.facts.unwrap();
        assert_eq!(f.view(None).daemon, stop::Daemon::StoppedByRequest);
        let Some(Daemon::Down(d)) = &s.status.header.daemon else {
            panic!()
        };
        assert!(!d.stopped && d.starting_since == Some(40.));
        assert_eq!(f.required().open_tests, ["suite"]);
        assert_eq!(f.required().untold_tests, ["suite"]);
        let failures = &f.recorded.as_ref().unwrap().failures;
        assert_eq!(failures.len(), 2);
        assert_eq!(failures[0].class, RecordedClass::Pending);
        assert_eq!(failures[1].class, RecordedClass::Matched);
        assert_eq!(f.untold_indices(), [failures[1].state_index]);
        assert_eq!(s.untold, [failures[1].check.clone()]);
    });
    r.sql(
        Main,
        "UPDATE main.known_states SET validity='current',pending_phase=NULL",
    );
    r.facts(&c, down(), |s| {
        assert_eq!(slow(&s), "failure");
        let f = s.facts.unwrap();
        assert_eq!(f.untold_indices().len(), 2);
        assert!(f.required().open_tests.is_empty() && f.fast.current_failure);
        assert!(f.end_turn(true, None).owed.contains_key(&FILE.into()));
    });
}

#[test]
#[ignore = "requires paired Node executables"]
fn conflicting_key_and_unwitnessed_setup_refuse_only_the_recorded_decision() {
    let (r, p, c) = recorded(RED);
    r.handoff(&p, &c);
    let refuse = || {
        assert!(
            r.observe(&c, Mode::RecordedStop(&r.env), down(), Plan::Facts, |_| ())
                .is_err()
        );
        r.observe(&c, Mode::History(&r.env), down(), Plan::Facts, |s| {
            assert!(!s.facts.unwrap().fast.current_failure)
        })
        .unwrap();
    };
    r.sql(
        Main,
        "INSERT INTO checks(kind,project,test_path,full_name,templated,first_seen_at)
        VALUES('setup','app','x.test.mjs','',0,1);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity,observed_at)
        VALUES('@wt',last_insert_rowid(),'pass','current',0)",
    );
    refuse();
    r.sql(
        Main,
        "UPDATE main.known_states SET validity='stale'
        WHERE check_id IN (SELECT id FROM checks WHERE kind='setup')",
    );
    r.facts(&c, down(), |s| assert_eq!(slow(&s), "pending"));
    r.sql(
        Main,
        "DELETE FROM main.known_states WHERE check_id IN (SELECT id FROM checks WHERE kind='setup');
        UPDATE main.test_file_keys SET key='L',pending='queued'",
    );
    refuse();
    r.sql(
        Main,
        "UPDATE main.known_states SET validity='pending',pending_phase='queued'",
    );
    r.facts(&c, down(), |s| assert_eq!(slow(&s), "pending"));
    r.facts(&c, stopped(), |s| assert_eq!(slow(&s), "silent"));
    r.sql(
        Main,
        "UPDATE main.test_file_keys SET key=NULL,pending=NULL;
        UPDATE main.known_states SET validity='stale',pending_phase=NULL",
    );
    r.facts(&c, stopped(), |s| {
        assert_eq!(slow(&s), "silent");
        assert_eq!(
            s.facts.unwrap().recorded.unwrap().failures[0].class,
            RecordedClass::Stale
        );
    });
    r.sql(
        Main,
        "UPDATE main.test_file_keys SET key=(SELECT key FROM results LIMIT 1);
        UPDATE main.known_states SET validity='current';
        DELETE FROM meta WHERE key LIKE 'dev.results.%'",
    );
    // A missing witness is no refusal, but neither a hold nor a pass (032-545).
    for (presence, slot) in [(down(), "pending"), (stopped(), "silent")] {
        r.facts(&c, presence, |s| {
            assert_eq!(slow(&s), slot);
            assert!(s.untold.is_empty());
            let f = s.facts.unwrap();
            assert!(!f.fast.current_failure);
            assert_eq!(f.required().open_tests, ["suite"]);
            assert_eq!(
                f.recorded.unwrap().failures[0].class,
                RecordedClass::Unknown
            );
        });
    }
}

#[test]
fn revision_zero_checkpoint_and_no_edit_depend_on_the_scan_or_clean_registered_head() {
    let r = Rig::new();
    let (_, c) = r.start("s", Harness::Codex, "startup");
    r.sql(
        Main,
        r#"INSERT INTO checkpoints VALUES('all','@wt',0,'run-all','[]',1,2,'completed');
        UPDATE meta SET value='{"s\nmain":{"since":0,"gaps":[],"scanned":1,"head":"abc"}}'
        WHERE key='revision-registered:@wt';
        UPDATE worktrees SET daemon_socket='scratch',daemon_started_at=1,daemon_heartbeat_at=1,
            daemon_heartbeat_interval_ms=10,daemon_version='v'"#,
    );
    let guard = r.facts(&c, down(), |s| {
        let f = s.facts.unwrap();
        assert_eq!(f.view(None).revision, 0);
        assert!(f.fast.full_at_revision && f.view(None).unchanged());
        s.guard
    });
    r.sql(Main, "UPDATE worktrees SET daemon_started_at=2");
    assert!(!r.read(|tx| guard.revalidate(tx)));
    r.facts(&c, down(), |s| {
        let f = s.facts.unwrap();
        assert!(f.view(None).needs_tree() && !f.view(None).unchanged());
        assert!(f.view(Some("abc")).unchanged());
        assert!(!f.view(Some("other")).unchanged());
    });
}

#[test]
fn stopped_lint_block_survives_pending_and_side_changes_fence_the_read() {
    let r = Rig::new();
    fs::write(
        r.env.root().join("squeal.config.json"),
        r#"{
        "lint":{"enabled":true,"blocking":true},
        "checks":[{"name":"last","lint":true,"at":"stop"}]}"#,
    )
    .unwrap();
    let (_, c) = r.start("s", Harness::Codex, "startup");
    r.sql(
        Main,
        "INSERT INTO revisions VALUES('@wt',1,5,NULL,0,'watch','[]')",
    );
    r.sql(
        StoreKind::Lint,
        r#"INSERT INTO checks VALUES(1,'x.js','eslint'),(2,'z.js','eslint');
        INSERT INTO states VALUES('@wt',1,'fail','K','fail','F','blob',1,0,NULL,10),
        ('@wt',2,'pending',NULL,NULL,NULL,NULL,NULL,0,NULL,10);
        INSERT INTO transitions VALUES(
        NULL,'@wt',1,'pass-to-fail','[{"rule":"a","message":"bad"}]','[]',1,10)"#,
    );
    r.facts(&c, stopped(), |s| {
        let f = s.facts.as_ref().unwrap();
        let req = f.required();
        assert_eq!(req.open_lint, ["last"]);
        assert!(req.blocking_lint && !f.fast.current_failure);
        let event = squeal_hooks::Event::Stop {
            active: true,
            guarded: false,
        };
        let stop::Entry::Fast(mut fast) = stop::enter(Harness::Codex, &event, true, 0, 50, 1500.)
        else {
            panic!()
        };
        let stop::FastAction::Speak(report) = fast.poll(60, &f.view(None), &req, &f.fast) else {
            panic!("expected quiet required hold")
        };
        assert!(report.count_hold && report.stopped_notice);
        r.sql(StoreKind::Lint, "DELETE FROM states WHERE check_id=2");
        assert!(s.recheck().is_err());
    });
}
