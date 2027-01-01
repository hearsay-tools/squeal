//! 032-706: the results that the hooks of a turn decoded stay to its end.
use super::*;
use crate::writer;

const MAIN: &str = "s";
const PROMPT: Event = Event::Prompt { interactive: true };
const TOOL: Event = Event::PostToolBatch { edited: false };
const STOP: Event = Event::Stop {
    active: false,
    guarded: false,
};

/// The message of one hook of `session`, which arrives.
pub(in super::super) fn says(p: &Pair, session: &str, hook: Hook) -> Option<String> {
    let hook = Hook {
        session: session.into(),
        ..hook
    };
    let reply = p.here(&hook).unwrap();
    let Reply::Answer { answer, report, .. } = reply else {
        panic!("expected an answer")
    };
    if let Some(report) = report {
        vote(&p.f, &p.id, &hook, report, true);
    }
    match answer {
        Answer::Context(text) | Answer::Block(text) => Some(text.as_str().unwrap().into()),
        _ => None,
    }
}

fn at(p: &Pair, session: &str, now: Event) -> Option<String> {
    says(p, session, event(Harness::ClaudeCode, "main", None, now))
}

fn starts(p: &Pair, session: &str) -> String {
    let source = Some(squeal_json::JsString::from("startup"));
    let origin = Origin::Start {
        source: source.clone(),
    };
    let opened = disposition_in(&p.f, Harness::ClaudeCode, (session, "main"), origin);
    let LifecycleReply::Opened(g) = opened.unwrap() else {
        panic!("expected open")
    };
    let start = Event::Start { source };
    says(
        p,
        session,
        event(Harness::ClaudeCode, "main", Some(g), start),
    )
    .unwrap()
}

fn regressions(text: Option<String>) -> usize {
    text.map_or(0, |t| t.matches("PASS -> FAIL").count())
}

/// A turn without news, whose results are decoded then.
fn decoded() -> Pair {
    let p = Pair::new();
    fixed(&p);
    assert!(news(p.batch()).unwrap().contains("FAIL -> PASS"));
    at(&p, MAIN, PROMPT);
    assert_eq!(at(&p, MAIN, STOP), None);
    p
}

/// Whether the daemon has decoded results of any worktree.
fn held(p: &Pair) -> bool {
    writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
        Ok(writer::epoch(tx).unwrap().warm())
    })
    .unwrap()
}

/// The same of the worktree of `MAIN` alone.
fn held_here(p: &Pair) -> bool {
    writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
        let sql = "SELECT worktree_id FROM consumers WHERE session_id=?";
        let wt: String = tx.query_row(sql, [MAIN], |r| r.get(0))?;
        Ok(writer::epoch(tx).unwrap().holds(&wt))
    })
    .unwrap()
}

/// They cost memory for each worktree, so an agent that waits has none.
#[test]
#[ignore = "requires paired Node executables"]
fn a_turn_decodes_the_results_once_and_lets_go_of_them_at_its_end() {
    let p = decoded();
    for turn in 0..3 {
        assert!(!held(&p), "turn {turn}");
        assert_eq!(at(&p, MAIN, PROMPT), None);
        // Its first tool hook answers, and has them decoded beside.
        assert_eq!(at(&p, MAIN, TOOL), None);
        wait(|| held(&p));
        FETCHED.take();
        assert_eq!(at(&p, MAIN, TOOL), None);
        assert_eq!(at(&p, MAIN, STOP), None);
        assert_eq!(FETCHED.take(), 0, "turn {turn}");
    }
    // What a run stores in the turn is read and told, once.
    at(&p, MAIN, PROMPT);
    run(&p.f, &p.id, &again());
    assert_eq!(regressions(at(&p, MAIN, STOP)), 1);
    p.silent();
}

/// Another program, or a person, can send an agent back to work after its Stop.
/// What its next hook says is what it says beside results that are still there.
#[test]
#[ignore = "requires paired Node executables"]
fn an_agent_that_goes_on_after_its_stop_is_told_the_same_once() {
    let hooks: [fn() -> Event; 3] = [|| TOOL, || PROMPT, || STOP];
    for next in hooks {
        let said = [true, false].map(|there| {
            let p = decoded();
            starts(&p, "t");
            at(&p, "t", PROMPT);
            assert_eq!(at(&p, MAIN, PROMPT), None);
            assert_eq!(at(&p, MAIN, STOP), None);
            if !there {
                assert_eq!(at(&p, "t", STOP), None);
            }
            assert_eq!(held(&p), there, "the other session is in its turn");
            run(&p.f, &p.id, &again());
            let text = at(&p, MAIN, next());
            for event in [TOOL, STOP, PROMPT, STOP] {
                assert_eq!(at(&p, MAIN, event), None);
            }
            text.expect("the failure")
        });
        assert_eq!(said[0].matches("PASS -> FAIL").count(), 1, "{}", said[0]);
        assert_eq!(said[0], said[1]);
    }
}

/// What the agent was not told yet is still its news.
#[test]
#[ignore = "requires paired Node executables"]
fn the_stop_of_a_subagent_takes_no_message_from_its_agent() {
    let p = decoded();
    assert_eq!(at(&p, MAIN, PROMPT), None);
    run(&p.f, &p.id, &again());
    let origin = Origin::Start { source: None };
    let opened = disposition_in(&p.f, Harness::ClaudeCode, (MAIN, "kid"), origin);
    let LifecycleReply::Opened(g) = opened.unwrap() else {
        panic!("expected open")
    };
    let stop = Event::SubagentStop {
        active: false,
        fork: false,
    };
    says(&p, MAIN, event(Harness::ClaudeCode, "kid", Some(g), stop));
    assert_eq!(regressions(at(&p, MAIN, STOP)), 1);
    for event in [STOP, PROMPT, TOOL, STOP] {
        assert_eq!(at(&p, MAIN, event), None);
    }
}

/// An agent of the other worktree of the clone.
fn opens(p: &Pair, agent: &str) -> Generation {
    let source = Some(squeal_json::JsString::from("startup"));
    let origin = Origin::Start { source };
    let action = Lifecycle::Open {
        origin,
        process: None,
    };
    let LifecycleReply::Opened(g) = ends(p, &p.peer, agent, action) else {
        panic!("expected open")
    };
    g
}

fn ends(p: &Pair, root: &std::path::Path, agent: &str, action: Lifecycle) -> LifecycleReply {
    let hook = squeal_hooks::Hook {
        harness: Harness::ClaudeCode,
        session: if root == p.peer { "far" } else { MAIN }.into(),
        agent: agent.into(),
        action,
    };
    let root = root.into();
    let reply = (p.f.service).dispatch(Request::HookLifecycle { root, hook }, end());
    LifecycleReply::decode(&reply.unwrap()).unwrap()
}

/// A hook of the other worktree's subagent, with the vote on what it says.
fn child(p: &Pair, g: Option<Generation>, now: Event) {
    let mut hook = event(Harness::ClaudeCode, "kid", g, now);
    hook.session = "far".into();
    let send = |hook: &Hook| {
        let request = Request::Hook {
            registration: p.peer_id.clone(),
            root: p.peer.clone(),
            hook: hook.clone(),
        };
        Reply::decode(&p.f.service.dispatch(request, end()).unwrap()).unwrap()
    };
    if let Reply::Answer {
        report: Some(report),
        ..
    } = send(&hook)
    {
        hook.action = Action::Verdict {
            report,
            accepted: true,
        };
        send(&hook);
    }
}

fn agents(p: &Pair, session: &str) -> i64 {
    writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
        let sql = "SELECT count(*) FROM consumers WHERE session_id=?";
        tx.query_row(sql, [session], |r| r.get(0))
    })
    .unwrap()
}

/// Each of these wrote that it might have changed any result of the clone.
#[test]
#[ignore = "requires paired Node executables"]
fn an_agent_of_one_worktree_takes_no_results_from_another() {
    for (what, left) in [("a call", 2), ("a stop", 1), ("the end", 0)] {
        let p = decoded();
        opens(&p, "main");
        let kid = opens(&p, "kid");
        child(&p, Some(kid), Event::SubagentStart { source: None });
        assert_eq!(agents(&p, "far"), 2);
        assert_eq!(at(&p, MAIN, PROMPT), None);
        assert_eq!(at(&p, MAIN, TOOL), None);
        wait(|| held_here(&p));
        match left {
            2 => child(&p, None, TOOL),
            1 => {
                let (active, fork) = (false, false);
                child(&p, None, Event::SubagentStop { active, fork });
            }
            _ => {
                let action = Lifecycle::EndSession { generation: None };
                ends(&p, &p.peer, "main", action);
            }
        }
        assert_eq!(agents(&p, "far"), left, "{what}");
        FETCHED.take();
        assert_eq!(at(&p, MAIN, STOP), None);
        assert_eq!(FETCHED.take(), 0, "{what}");
    }
}

/// The end of a session is the end of its turn too.
#[test]
#[ignore = "requires paired Node executables"]
fn a_session_that_ends_lets_go_of_what_it_alone_used() {
    for alone in [true, false] {
        let p = decoded();
        // Its start reads them too.
        if !alone {
            starts(&p, "t");
        }
        for event in [|| PROMPT, || TOOL] {
            assert_eq!(at(&p, MAIN, event()), None);
            if !alone {
                assert_eq!(at(&p, "t", event()), None);
            }
        }
        wait(|| held(&p));
        // A hook that has nothing to tell is a use of them as well.
        assert_eq!(at(&p, MAIN, TOOL), None);
        if !alone {
            assert_eq!(at(&p, "t", TOOL), None);
        }
        let action = Lifecycle::EndSession { generation: None };
        ends(&p, &p.f.settings.root, "main", action);
        assert_eq!(agents(&p, MAIN), 0);
        assert_eq!(held(&p), !alone);
    }
}

/// What one session was told is not what the other was.
#[test]
#[ignore = "requires paired Node executables"]
fn each_of_two_sessions_is_told_once_whatever_the_other_decoded() {
    let p = decoded();
    starts(&p, "t");
    run(&p.f, &p.id, &again());
    assert_eq!(regressions(at(&p, MAIN, PROMPT)), 1);
    assert_eq!(at(&p, MAIN, STOP), None);
    assert_eq!(regressions(at(&p, "t", PROMPT)), 1);
    for session in ["t", MAIN] {
        assert_eq!(at(&p, session, PROMPT), None, "{session}");
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
}

/// Only when it was first seen stays from before: what changed since then.
fn without_changes(text: &str) -> String {
    let lines = text
        .lines()
        .filter(|l| !l.contains("since this session started"));
    lines.collect::<Vec<_>>().join("\n")
}

/// A session that starts again knows as little as a new one.
#[test]
#[ignore = "requires paired Node executables"]
fn a_session_that_starts_again_is_told_what_a_new_one_is_told() {
    let p = decoded();
    run(&p.f, &p.id, &again());
    assert_eq!(regressions(at(&p, MAIN, PROMPT)), 1);
    assert_eq!(at(&p, MAIN, STOP), None);
    let reset = starts(&p, MAIN);
    let new = starts(&p, "new");
    assert!(new.contains("x.test.mjs > works"), "{new}");
    assert_eq!(without_changes(&reset), without_changes(&new));
    run(&p.f, &p.id, PASS);
    for session in [MAIN, "new"] {
        let told = at(&p, session, STOP).expect("the fix");
        assert_eq!(told.matches("FAIL -> PASS").count(), 1, "{told}");
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
}

/// Another process writes the store between two turns.
#[test]
#[ignore = "requires paired Node executables"]
fn a_later_turn_reads_what_another_process_wrote() {
    let p = decoded();
    starts(&p, "t");
    run(&p.f, &p.id, &again());
    for session in [MAIN, "t"] {
        assert_eq!(regressions(at(&p, session, PROMPT)), 1, "{session}");
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
    let path = p.f.service.scratch.database(StoreKind::Main).unwrap();
    let other = rusqlite::Connection::open(path).unwrap();
    other.busy_timeout(Duration::from_secs(5)).unwrap();
    let sql = "UPDATE consumer_views SET outcome='pass' WHERE session_id='t' AND outcome='fail'";
    assert_eq!(other.execute(sql, []).unwrap(), 1);
    FETCHED.take();
    assert_eq!(regressions(at(&p, "t", STOP)), 1);
    assert!(FETCHED.take() > 0);
    for session in ["t", MAIN] {
        assert_eq!(at(&p, session, STOP), None, "{session}");
    }
}
