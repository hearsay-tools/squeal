//! 032-384 S3: a Pi or OpenCode wait on History is one immediate idle
//! probe on the pinned turn: owed news with its report and normal vote,
//! else null, in this call. No park, no Seen, no synthetic timeout.
use super::turn_end::*;
use super::*;
use crate::service::{
    HistoryAccess, HistoryRequest,
    hooks::drive::{Applied, immediate},
};
use crate::writer::{Job, Priority};
use crate::{consumers::Turn, settlement::Action as Write};
use squeal_hooks::stop::{Idle, Saved};
use squeal_hooks::{Answer, Generation, Reply as Hooked};

const RED: &str = "UPDATE main.known_states SET outcome='fail',validity='pending',fingerprint='A',summary='broken' WHERE check_id=1";

/// As the Claude History idle tests: one passing check on `x` at key K,
/// and an idle End that owes `x` at K.
fn owed(js: &Js, harness: Harness, g: &Generation) {
    let root = js.f.settings.root.to_str().unwrap().to_owned();
    let mut ticket = js.f.service.writers[0]
        .submit(Job::new("js", Priority::Edit, move |tx| {
            crate::ledger::register(tx, &root, &format!("{root}/.git"), true, 1)
        }))
        .unwrap();
    repo::wait(|| ticket.poll().is_some());
    js.write("INSERT INTO revisions VALUES('@id',1,1,NULL,0,'watch','[]');
        INSERT INTO main.test_file_keys VALUES('@id','app','x','K',1,NULL);
        INSERT INTO checks(id,kind,project,test_path,full_name,templated,first_seen_at) VALUES(1,'test','app','x','case',0,1);
        INSERT INTO main.known_states(worktree_id,check_id,outcome,validity) VALUES('@id',1,'pass','current');");
    let hook = js.prepare(harness, Some(g), Event::Wait { timeout_ms: 1 });
    let idle = Idle {
        owed: [("app\0x".into(), Saved::Key(Some("K".into())))].into(),
        revision: Some(1),
        handoff_ms: Some(2),
        ..Default::default()
    };
    let request = HistoryRequest::Prepare(None);
    HistoryAccess(&js.f.service)
        .admit_as(
            true,
            &js.f.settings,
            &hook,
            request,
            Some(&js.epoch),
            end(),
            |h| {
                let ctx = h.call()?;
                let hold = immediate(ctx, Write::CountHold { holds: 0 }, |_| Ok(true))?;
                assert_eq!(hold, Applied::Done);
                let at_revision = Some(1);
                let ended = immediate(ctx, Write::End { idle, at_revision }, |_| Ok(true))?;
                assert_eq!(ended, Applied::Done);
                Ok(())
            },
        )
        .unwrap();
}

fn wait(js: &Js, harness: Harness, g: &Generation, timeout_ms: u32) -> Result<Hooked> {
    js.send(js.prepare(harness, Some(g), Event::Wait { timeout_ms }))
}

/// The null answer: no report, no text, the pinned generation.
fn null(reply: Hooked, g: &Generation) {
    assert!(
        matches!(
            &reply,
            Hooked::Answer {
                generation: Some(at),
                report: None,
                answer: Answer::Text(None),
            } if at == g
        ),
        "{}",
        text(&reply)
    );
}

fn same(a: &Turn, b: &Turn) -> bool {
    a == b
}

/// Nothing owed: an hour-long wait answers null at once, writes nothing
/// (no Seen, no timeout), leaves no parked waiter, and repeats.
#[test]
fn a_quiet_wait_answers_null_at_once_without_effects() {
    for harness in [Harness::Pi, Harness::OpenCode] {
        let js = Js::new(harness);
        let g = in_turn(&js, harness);
        let reply = settle(&js, harness, &g).unwrap();
        assert!(js.turn(harness).idle.is_some(), "{}", text(&reply));
        let before = js.turn(harness);
        for _ in 0..2 {
            let at = Instant::now();
            null(
                wait(&js, harness, &g, squeal_hooks::MAX_WAIT_MS).unwrap(),
                &g,
            );
            assert!(at.elapsed() < Duration::from_secs(2), "{harness:?}");
            assert!(same(&js.turn(harness), &before), "{harness:?}");
        }
        assert!(js.f.engine().is_none());
    }
}

/// Owed news: the wait offers it under a report; a rejected vote keeps it
/// owed for the next wait, an accepted one pays it, then null. (A probe
/// while `x` still passes at K trims the owed set, as a live wait does.)
#[test]
fn owed_news_wakes_once_with_the_normal_vote() {
    for harness in [Harness::Pi, Harness::OpenCode] {
        let js = Js::new(harness);
        let g = in_turn(&js, harness);
        owed(&js, harness, &g);
        js.write(RED);
        for accepted in [false, true] {
            let reply = wait(&js, harness, &g, 60_000).unwrap();
            let shown = text(&reply);
            let (Hooked::Answer {
                report: Some(report),
                answer: Answer::Text(Some(news)),
                ..
            }
            | Hooked::PiAnswer {
                report: Some(report),
                answer: Answer::Text(Some(news)),
                ..
            }) = reply
            else {
                panic!("{harness:?}: {shown}")
            };
            let news = news.as_str().unwrap();
            assert!(
                news.contains("FAIL  [app] x > case") && news.contains("broken"),
                "{shown}"
            );
            assert!(news.contains("The daemon is stopped until"), "{shown}");
            vote(&js, harness, report, accepted);
        }
        null(wait(&js, harness, &g, 60_000).unwrap(), &g);
        assert!(js.f.engine().is_none());
    }
}

/// The wait keeps the exact generation and epoch, and stays JS-only.
#[test]
fn a_history_wait_needs_the_exact_generation_and_epoch() {
    let js = Js::new(Harness::Pi);
    let stale = js.generation.clone();
    let g = in_turn(&js, Harness::Pi);
    assert!(wait(&js, Harness::Pi, &stale, 1_000).is_err());
    let other = format!("h{}", "0".repeat(32));
    let hook = js.prepare(Harness::Pi, Some(&g), Event::Wait { timeout_ms: 1_000 });
    assert_eq!(js.call(&other, hook).err(), Some(Refusal::Conflict));
    let mut shell = js.prepare(Harness::Pi, Some(&g), Event::Wait { timeout_ms: 1_000 });
    shell.harness = Harness::ClaudeCode;
    assert_eq!(js.send(shell).err(), Some(Refusal::Invalid));
}
