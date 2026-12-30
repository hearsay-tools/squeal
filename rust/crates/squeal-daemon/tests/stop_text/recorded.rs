use super::*;
use squeal_daemon::hook_read::{Mode, Plan, Request, Step};

use StoreKind::Main;
use squeal_daemon::consumers::Change;
use squeal_json::{JsString, object};
use witness::failures;

impl Rig {
    pub(super) fn recorded(&self, stopped: bool, inspect: impl FnOnce(Step<'_>)) {
        let req = Request {
            writing: None,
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
                since: Some(10),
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
            text.contains("Recorded at revision 1; workspace not verified")
                && text.contains("after 1.3 s 1 later test file is still not fully matched to the recorded keys at revision 1: a.")
                && text.contains("after the earlier group, which has 1 test file pending.")
                && text.contains("`'/path to/sq' run later --wait`")
                && !text.contains("current"),
            "{text}"
        );
    });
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
        let header = stop_text::recorded_header(&s.status).unwrap();
        let title = "SQUEAL · changes".into();
        let head = header
            .context(
                s.display,
                Default::default(),
                true,
                &Default::default(),
                squeal_hooks::header::Headline {
                    tests: Some(&title),
                    ..Default::default()
                },
                None,
            )
            .unwrap();
        let news = js![head, "\n", js::join(&lines, "\n")];
        let content = news.as_str().unwrap();
        assert_eq!(content.matches("run later --wait 60000").count(), 1);
        assert!(
            content.contains("No daemon has validated since 00:00:00"),
            "{content}"
        );
        assert!(!content.contains("Known failures: 0") && !content.contains("not run at revision"));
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

#[test]
fn a_completed_checkpoint_at_the_decision_revision_does_not_override_an_install_wait() {
    let r = failures(1);
    r.sql(
        Main,
        "INSERT INTO checkpoints VALUES('old','@id',1,'run-all','[]',1,2,'completed')",
    );
    r.recorded(false, |s| {
        let t = fast(&s);
        assert!(t.as_str().unwrap().contains("no full-suite checkpoint completed at revision 2; the last one completed at revision 1. `'/path to/sq' run --all` starts one."));
    });
    r.sql(
        Main,
        "INSERT INTO checkpoints VALUES('all','@id',2,'run-all','[]',2,3,'completed')",
    );
    r.recorded(false, |s| {
        assert!(!fast(&s).as_str().unwrap().contains("stop.requireFullSuite"))
    });
    r.sql(Main,r#"INSERT INTO meta VALUES('awaiting-install.@id','["pkg"]'),('install-command.@id','pnpm install --frozen-lockfile')"#);
    r.recorded(false, |s| {
        let t = fast(&s);
        let text = t.as_str().unwrap();
        assert!(text.contains("while awaiting dependency installation; the last one completed at revision 2. `'/path to/sq' run --all` starts one."),"{text}");
        assert!(text.contains("Awaiting dependency installation in pkg (`pnpm install --frozen-lockfile`)"));
        assert!(!text.contains("no full-suite checkpoint completed"));
    });
}

#[test]
fn recorded_reason_and_status_have_separate_bounds_and_do_not_clip_the_fallback() {
    let r = failures(6);
    r.recorded(false, |mut s| {
        let t = fast(&s);
        let (reason, fallback) = t.as_str().unwrap().split_once("\n\n").unwrap();
        assert_eq!(reason.matches("(failed at revision 1)").count(), 10);
        assert!(reason.contains("12 failures (matched)") && reason.contains(" and 2 more"));
        assert_eq!(fallback.matches("(failed at revision 1)").count(), 5);
        assert!(fallback.contains("12 failures (matched)") && fallback.contains(" and 7 more"));
        let f = s.facts.as_ref().unwrap();
        let d = Display {
            command: &"🧪".repeat(4000).into(),
            zone: &UTC,
        };
        let lines = stop_text::recorded_lines(f.recorded.as_ref().unwrap(), &s.status, &d).unwrap();
        let tail = js::join(&lines, "\n");
        assert!(tail.len_utf16() > 10_000);
        let fast = stop_text::fast(&report(f, false), f, &s.status, &d, None).unwrap();
        let slow = stop_text::slow(&waited(f, 0), f, &s.status, &d, &s.untold)
            .unwrap()
            .finish(None);
        for block in [fast, slow] {
            let status = block.as_str().unwrap().split_once("\n\n").unwrap().1;
            assert_eq!(
                status,
                fallback.replace(COMMAND, d.command.as_str().unwrap())
            );
            assert!(status.ends_with(tail.as_str().unwrap()));
        }
        // A large but valid frame is allowed. A malformed projection is not.
        std::sync::Arc::get_mut(&mut s.status).unwrap().raw = squeal_json::Value::Null;
        assert!(stop_text::fast(&report(f, false), f, &s.status, &d, None).is_err());
        assert!(stop_text::slow(&waited(f, 0), f, &s.status, &d, &s.untold).is_err());
    });
}

#[test]
fn withdrawn_keys_no_longer_match_but_keep_observation_and_slow_advice() {
    let r = failures(1);
    fs::write(r.env.root().join("squeal.config.json"),
        r#"{"slow":{"include":["**/a","**/b"]},"stop":{"requireSlowSuite":true,"blockOnKnownFailures":true}}"#).unwrap();
    r.sql(
        Main,
        "UPDATE test_file_keys SET key=NULL;
        UPDATE known_states SET validity='stale'",
    );
    r.recorded(false, |s| {
        let t = fast(&s);
        let text = t.as_str().unwrap();
        assert!(!text.contains("stop.blockOnKnownFailures"));
        assert!(
            text.contains("stop.requireSlowSuite")
                && text.contains("`'/path to/sq' run --slow --wait`"),
            "{text}"
        );
        assert!(
            text.contains("2 failures (stale)")
                && text.contains("[app] a > red0 (failed at revision 1)")
        );
        assert!(
            text.contains("Slow tier: 2 test files listed; 0 pending.")
                && text.contains("`'/path to/sq' run --slow --wait 60000`"),
            "{text}"
        );
        assert!(!text.contains("not run at revision") && !text.contains("current"));
    });
}
