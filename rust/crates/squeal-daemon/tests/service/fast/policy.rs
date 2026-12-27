use super::*;

pub(super) fn delayed(active: bool) -> Hook {
    let mut h = stop(
        "main",
        Event::Stop {
            active,
            guarded: false,
        },
    );
    let Action::Prepare(p) = &mut h.action else {
        unreachable!()
    };
    p.started_ms -= 550;
    h
}

pub(super) fn block(reply: Reply) -> (String, Option<ReportId>) {
    let Reply::Answer {
        answer: Answer::Block(text),
        report,
        ..
    } = reply
    else {
        panic!("{:?}", reply.encode())
    };
    (text.as_str().unwrap().to_owned(), report)
}

#[test]
#[ignore = "requires paired Node executables"]
fn no_record_after_grace_charges_immediately_even_on_quiet_codex() {
    let config = format!(r#"{REQUIRED},"stop":{{"maxHolds":1}}"#);
    let c = Case::new(Harness::Codex, &config, RED);
    c.open("main");
    let Reply::Pending { wait, .. } = still(|| c.main(true)) else {
        panic!("expected grace")
    };
    c.act("main", settlement::Action::Prompt);
    let mut h = prepare("main", None);
    h.action = Action::Poll(wait);
    assert_eq!(c.refused(h), Refusal::Conflict);
    let (text, id) = block(c.request(delayed(true)));
    assert!(text.contains("sq run suite --wait"), "{text}");
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    for _ in 0..2 {
        assert!(matches!(
            c.main(true),
            Reply::Answer {
                answer: Answer::Silent,
                report: None,
                ..
            }
        ));
    }
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_main_seed_is_once_and_only_current_failure_can_keep_blocking() {
    let config = format!(r#"{REQUIRED},"stop":{{"blockOnKnownFailures":true}}"#);
    let c = Case::new(Harness::ClaudeCode, &config, RED);
    c.fail();
    // With the real clock: the hook gives the daemon 1.8 s.
    let began = Instant::now();
    let reply = c.main(false);
    let took = began.elapsed();
    assert!(took < Duration::from_millis(1800), "{took:?}");
    let (text, id) = block(reply);
    assert!(
        id.is_none() && text.contains("red") && text.contains("blockOnKnownFailures"),
        "{text}"
    );
    assert!(matches!(
        c.main(true),
        Reply::Answer {
            answer: Answer::Silent,
            report: None,
            ..
        }
    ));
    let (text, id) = block(c.main(false));
    assert!(id.is_none() && text.contains("blockOnKnownFailures"));
}

#[test]
#[ignore = "requires paired Node executables"]
fn codex_child_empty_output_still_owns_its_vote_and_departure() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    assert!(matches!(
        c.child(false, false),
        Reply::Answer {
            generation: None,
            ..
        }
    ));
    c.editor("child");
    c.fail();
    for accepted in [false, true] {
        let reply = c.child(true, false);
        let Reply::Answer {
            answer: Answer::Silent,
            report: Some(id),
            ..
        } = reply
        else {
            panic!("{:?}", reply.encode())
        };
        assert!(c.turn("child").unwrap().1.is_some());
        c.vote("child", id, accepted);
        assert_eq!(c.turn("child").is_none(), accepted);
    }
    assert!(matches!(
        c.child(true, false),
        Reply::Answer {
            generation: None,
            ..
        }
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn blocked_child_clears_exact_mark_only_with_accepted_delta_then_fork_cleans_up() {
    let config = format!(r#"{REQUIRED},"stop":{{"requireFullSuite":true}}"#);
    let c = Case::new(Harness::ClaudeCode, &config, RED);
    c.open("main");
    c.editor("child");
    c.fail();
    for accepted in [false, true] {
        let (text, id) = block(c.child(false, false));
        assert!(
            text.contains("sq run --all") && text.contains("red"),
            "{text}"
        );
        assert!(c.turn("child").unwrap().1.is_some());
        c.vote("child", id.unwrap(), accepted);
        assert_eq!(c.turn("child").unwrap().1.is_none(), accepted);
    }
    assert!(block(c.child(false, false)).1.is_none());
    assert!(c.turn("child").unwrap().1.is_none());
    assert!(matches!(
        c.child(false, true),
        Reply::Answer {
            answer: Answer::Silent,
            ..
        }
    ));
    assert!(c.turn("child").is_none() && c.turn("main").is_some());
}

#[test]
#[ignore = "requires paired Node executables"]
fn idle_poll_after_record_timeout_counts_no_news_hold_on_own_new_turn() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.open("main");
    let clock = EventClock::start();
    let Reply::Pending { wait, .. } = c.main(false) else {
        panic!("expected grace")
    };
    // Let the server's original (not the poll's) 500 ms deadline expire.
    clock.advance(510);
    let (text, id) = block(c.poll(wait));
    drop(clock);
    assert!(text.contains("sq run suite --wait") && id.is_none());
    let (turn, _) = c.turn("main").unwrap();
    assert!(turn.idle.is_none() && turn.holds == 1);
    assert!(matches!(
        c.main(false),
        Reply::Answer {
            answer: Answer::Silent,
            ..
        }
    ));
}

#[test]
#[ignore = "requires paired Node executables"]
fn resumed_child_cannot_be_removed_by_late_acceptance() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.editor("child");
    c.act("child", settlement::Action::Prompt);
    c.fail();
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Context(_),
        ..
    } = c.child(true, false)
    else {
        panic!("expected delivery")
    };
    // Model the clearing write of a continuation with the same active turn.
    c.act("child", settlement::Action::Leaving(None));
    let mut h = prepare("child", None);
    h.action = Action::Verdict {
        report,
        accepted: true,
    };
    assert_eq!(c.refused(h), Refusal::Conflict);
    assert!(c.turn("child").unwrap().1.is_none());
    let Reply::Answer {
        report: Some(id),
        answer: Answer::Context(_),
        ..
    } = c.child(true, false)
    else {
        panic!("lost delivery")
    };
    c.vote("child", id, true);
    assert!(c.turn("child").is_none());
}

#[test]
#[ignore = "requires paired Node executables"]
fn real_child_marks_anew_even_after_an_unsettled_departure() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.editor("child");
    c.act("child", settlement::Action::Leaving(Some(1)));
    c.fail();
    let Reply::Answer {
        report: Some(id), ..
    } = c.child(true, false)
    else {
        panic!("expected delivery")
    };
    assert_ne!(c.turn("child").unwrap().1.unwrap(), 1);
    c.vote("child", id, false);
}
