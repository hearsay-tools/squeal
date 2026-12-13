use super::*;
use squeal_daemon::hook_read::{Mode, Plan, Request, Step};

use StoreKind::Main;
use squeal_daemon::{consumers::Change, results};
use squeal_engine::{
    assembly::PendingRun,
    outcomes::{Completion as Completed, Current, Outcomes, Selection},
    revision::{Batch, Candidate, Disk, HeadState, Ledger, Trigger},
};
use squeal_json::{JsString, Value, array, object};
use squeal_keys::files::ObjectFormat;
use squeal_store::repos::TestFileRef;

impl Rig {
    fn recorded(&self, stopped: bool, inspect: impl FnOnce(Step<'_>)) {
        let req = Request {
            pin: &self.pin,
            turn: 7,
            harness: Harness::Codex,
            endpoint: false,
            process: None,
            command: &COMMAND.into(),
            at: 60,
            end: end(),
        };
        req.observe(
            &self.scratch,
            Mode::RecordedStop(&self.env),
            Presence::down(Down {
                stopped,
                ..Default::default()
            }),
            Plan::Facts,
            |s| {
                s.recheck()?;
                inspect(s);
                Ok(())
            },
        )
        .unwrap();
    }
}

#[test]
fn recorded_wait_does_not_claim_a_current_workspace() {
    Rig::new().recorded(false, |s| {
        let f = s.facts.as_ref().unwrap();
        let hold = waited(f, 1);
        let text = stop_text::slow(&hold, f, &s.status, s.display, &s.untold)
            .unwrap()
            .finish(None);
        let text = text.as_str().unwrap();
        assert!(
            text.contains("Recorded at revision 1; workspace not verified"),
            "{text}"
        );
    });
}

// Real per-file result witnesses at 1. No engine tracks the later edit.
fn failures(n: usize) -> Rig {
    let r = Rig::new();
    let root = r.env.root();
    fs::write(
        root.join("squeal.config.json"),
        CHECKS.replace(
            "\"maxHolds\":2",
            r#""maxHolds":2,"blockOnKnownFailures":true,"requireFullSuite":true"#,
        ),
    )
    .unwrap();
    let mut disk = Disk::new(root, ObjectFormat::Sha1, || 4_000_000_000_000).unwrap();
    let mut ledger = Ledger::default();
    let mut out = Outcomes::new(
        &r.pin.key().identity().worktree_id,
        TempRoots::new(&["/tmp"]),
    );
    let mut files = vec![];
    let mut candidates = vec![];
    let mut results = vec![];
    let mut completed = vec![];
    for path in ["a", "b"] {
        let file = TestFileRef::new("app", path);
        let input = ledger.intern(path.as_bytes()).unwrap();
        fs::write(root.join(path), "original").unwrap();
        candidates.push(Candidate::file(input));
        completed.push(file.json());
        files.push(Selection::new(file, "K", vec![input]));
        for i in 0..n {
            results.push(object! {
                "check"=>object!{"kind"=>"test","project"=>"app","testPath"=>path,"fullName"=>format!("red{i}")},
                "outcome"=>"fail","durationMs"=>1,"location"=>Value::Null,
                "errors"=>array![object!{"name"=>"Error","message"=>"bad","stack"=>"broken","location"=>Value::Null,"diff"=>Value::Null}]
            });
        }
    }
    let staged = ledger
        .stage(
            &mut disk,
            Batch {
                trigger: Trigger::Watch,
                created_at: 5,
                head: HeadState {
                    head: None,
                    dirty: true,
                    unmerged: None,
                },
                candidates,
            },
        )
        .unwrap();
    ledger.accept(staged).unwrap();
    out.start(1, "run", &ledger, files).unwrap();
    let reply = object! {"end"=>"completed","durationMs"=>1,"failure"=>Value::Null,"completedFiles"=>completed,"fileErrors"=>array![],"results"=>results};
    let batch = out
        .finish(1, Completed::Report(&reply), &ledger, &mut disk, 25, |_| {
            Some(Current::local("K"))
        })
        .unwrap();
    let captured = results::Captured::try_from(PendingRun {
        batch,
        started_at: 10,
        log_dir: root,
    })
    .unwrap();
    write(
        &r.writers,
        Main,
        Job::new("root", Priority::Edit, move |tx| {
            results::apply(tx, &captured)?;
            Ok(())
        }),
    );
    r.sql(
        Main,
        "INSERT INTO revisions VALUES('@id',2,45,NULL,0,'watch','[]');
        UPDATE test_file_keys SET pending=NULL;
        UPDATE meta SET value='2' WHERE key='refined.@id'",
    );
    fs::write(root.join("a"), "unwatched").unwrap();
    r
}

fn fast(s: &Step<'_>) -> JsString {
    let f = s.facts.as_ref().unwrap();
    stop_text::fast(&report(f, false), f, &s.status, s.display, None).unwrap()
}

#[test]
fn recorded_matches_and_a_same_key_retry_do_not_prove_the_files_now() {
    let r = failures(1);
    r.sql(
        Main,
        "UPDATE test_file_keys SET pending='queued' WHERE path='b'",
    );
    r.recorded(false, |s| {
        let f = s.facts.as_ref().unwrap();
        assert!(!f.fresh && f.required().open_tests.is_empty());
        let text = fast(&s);
        let text = text.as_str().unwrap();
        assert!(
            text.contains("2 failures (matched): [app] a > red0 (failed at revision 1)"),
            "{text}"
        );
        assert!(text.contains("Listed test files: 1 matched, 1 pending"));
        assert!(text.contains("Checks (excluding setup): 4 matched, 0 pending"));
        assert!(
            !text.contains("Known failures: 0")
                && !text.contains("current")
                && !text.contains("not run at revision"),
            "{text}"
        );
        let hold = waited(f, 1);
        let decided = || stop_text::slow(&hold, f, &s.status, s.display, &s.untold).unwrap();
        let full = decided().finish(None);
        let reason = full.as_str().unwrap().split_once("\n\n").unwrap().0;
        assert!(reason.contains("the later group") && reason.contains("the earlier group"));
        assert!(
            reason.contains("[app] a > red0 (failed at revision 1)"),
            "{reason}"
        );
        assert!(!reason.contains("ran at revision 2"));
        assert!(
            reason.contains(
                "`'/path to/sq' run later --wait` and `'/path to/sq' run earlier --wait`"
            )
        );
        let mut wrong = s.untold.clone();
        wrong.reverse();
        assert!(stop_text::slow(&hold, f, &s.status, s.display, &wrong).is_err());
        let lines =
            stop_text::recorded_lines(f.recorded.as_ref().unwrap(), &s.status, s.display).unwrap();
        let news = js!["SQUEAL · changes\n", js::join(&lines, "\n")];
        assert_eq!(
            decided().finish(Some((2, &news))),
            js![reason, "\n\n", news]
        );
        assert_eq!(decided().finish(Some((1, &news))), full);
        assert_eq!(decided().finish(Some((2, &JsString::new()))), full);
        let block =
            stop_text::fast(&report(f, true), f, &s.status, s.display, Some(&news)).unwrap();
        assert!(block.as_str().unwrap().ends_with(news.as_str().unwrap()));
    });
}

#[test]
fn mixed_pending_stale_and_matches_keep_observations_and_only_untold_hold() {
    let r = failures(2);
    r.sql(Main,"UPDATE known_states SET validity='pending',pending_phase='running' WHERE check_id IN (SELECT id FROM checks WHERE full_name='red0' AND test_path='a');
        UPDATE known_states SET validity='stale' WHERE check_id IN (SELECT id FROM checks WHERE full_name='red0' AND test_path='b');
        INSERT OR REPLACE INTO consumer_views(worktree_id,session_id,agent_id,check_id,outcome,fingerprint,told_at)
        SELECT '@id','s','main',check_id,'fail',fingerprint,45 FROM known_states WHERE check_id IN (SELECT id FROM checks WHERE full_name='red1' AND test_path='b')");
    let pin = r.pin.clone();
    write(
        &r.writers,
        Main,
        Job::new("root", Priority::Edit, move |tx| {
            consumers::apply(
                tx,
                &[pin.patch(tx, Change::Liveness(object! {"startingSince"=>40}))?],
            )
        }),
    );
    r.recorded(true, |s| {
        let f = s.facts.as_ref().unwrap();
        let text = fast(&s);
        let text = text.as_str().unwrap();
        let mut lines = text.lines();
        let reason = lines.next().unwrap();
        assert!(
            reason.contains("2 failures (matched)")
                && reason.contains("1 failure (pending): [app] a > red0 (failed at revision 1)")
                && reason.contains("1 failure (stale): [app] b > red0 (failed at revision 1)"),
            "{text}"
        );
        assert!(lines.next().unwrap().contains("stop.requireFullSuite"));
        assert!(lines.next().unwrap().contains("`'/path to/sq' start`"));
        assert!(text.contains("stopped by request") && !text.contains("daemon is starting"));
        let slow = stop_text::slow(&waited(f, 1), f, &s.status, s.display, &s.untold)
            .unwrap()
            .finish(None);
        let reason = slow.as_str().unwrap().split_once("\n\n").unwrap().0;
        assert!(
            reason.contains("[app] a > red1 (failed at revision 1)")
                && !reason.contains("[app] b")
                && !reason.contains("red0")
                && !reason.contains("stopped by request"),
            "{reason}"
        );
    });
}
