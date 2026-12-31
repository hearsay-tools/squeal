//! Real Node observations. Only the recorded keys survive engine retirement.
use super::super::history::{leave, prior, stopped, write};
use super::*;
use crate::service::{HistoryAccess, HistoryRequest};
use policy::block;
use std::ops::ControlFlow::Break;

const GREEN: &str = "import test from 'node:test';test('green',()=>{});";

fn recorded(agent: &str, test: &str) -> Case {
    let config =
        format!(r#"{REQUIRED},"stop":{{"blockOnKnownFailures":true,"requireFullSuite":true}}"#);
    let c = Case::new(Harness::Codex, &config, test);
    let generation = c.open(agent);
    let Reply::Answer {
        report: Some(id), ..
    } = c.request(prepare(agent, Some(generation)))
    else {
        panic!("expected registration")
    };
    c.vote(agent, id, true);
    let h = c.handle();
    h.request_groups(&["suite"], end()).unwrap();
    wait(|| h.hook_status(end()).unwrap().files[0].phase == Some(squeal_scheduler::Phase::Settled));
    c.f.service
        .unregister(&c.f.settings.root, &c.id, end())
        .unwrap();
    write(
        &c.f,
        "INSERT INTO revisions SELECT '@id',coalesce(max(number),0)+1,55,NULL,0,'watch','[]' FROM revisions;",
    );
    stopped(&c.f);
    // The disk now disagrees with the matched result.
    fs::write(
        c.f.settings.root.join("x.test.mjs"),
        if test == RED { GREEN } else { RED },
    )
    .unwrap();
    c
}

fn offer(c: &Case) -> Result<(Reply, String), Refusal> {
    let mut h = policy::delayed(false);
    h.harness = c.who;
    let expected = prior(&c.f, &h);
    let mut epoch = String::new();
    let mut won = false;
    let Break(value) = c.f.service.peer_fast(
        &c.f.settings,
        &h,
        hooks::peer_fast::Input::expected(&expected)?,
        end(),
        || {
            won = true;
            true
        },
        |route, reply| {
            let Some(crate::socket::native::Route::History(id)) = route else {
                panic!("expected a peer-bound terminal answer")
            };
            epoch = id;
            Ok(reply.encode()?)
        },
    )?
    else {
        panic!("unexpected wait")
    };
    assert!(won);
    Ok((Reply::decode(&value).unwrap(), epoch))
}

fn vote(c: &Case, epoch: &str, report: ReportId, accepted: bool) {
    let h = Hook {
        harness: c.who,
        action: Action::Verdict { report, accepted },
        ..prepare("main", None)
    };
    let value = HistoryAccess(&c.f.service)
        .admit(
            &c.f.settings,
            &h,
            HistoryRequest::Bound(epoch),
            end(),
            |access| Ok(hooks::drive(access.call()?, &h)?.encode()?),
        )
        .unwrap();
    assert!(Reply::decode(&value).unwrap().matches_control(&h.action));
}

#[test]
#[ignore = "requires paired Node executables"]
fn failure_news_survives_refusal_then_only_policy_and_status_repeat() {
    let c = recorded("main", RED);
    for accepted in [false, true] {
        let (reply, epoch) = offer(&c).unwrap();
        let (text, id) = block(reply);
        assert!(
            text.contains("workspace not verified")
                && text.contains("1 failure (matched)")
                && text.contains("red"),
            "{text}"
        );
        assert!(
            text.contains("Against the recorded keys at revision")
                && !text.contains("Known failures: 0"),
            "{text}"
        );
        assert!(
            text.find("stop.blockOnKnownFailures").unwrap() < text.find("sq run --all").unwrap(),
            "{text}"
        );
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
        assert!(matches!(offer(&c), Err(Refusal::Busy)));
        vote(&c, &epoch, id.unwrap(), accepted);
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
    }
    for _ in 0..2 {
        let (text, id) = block(offer(&c).unwrap().0);
        assert!(
            id.is_none()
                && text.contains("SQUEAL · status at revision")
                && text.contains("stop.blockOnKnownFailures"),
            "{text}"
        );
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn pass_matches_only_recorded_keys_and_pending_work_is_not_a_pass() {
    let c = recorded("main", GREEN);
    let (reply, epoch) = offer(&c).unwrap();
    let (text, id) = block(reply);
    assert!(
        text.contains("workspace not verified")
            && text.contains("Recorded failures: 0.")
            && text.contains("Listed test files: 1 matched"),
        "{text}"
    );
    assert!(
        text.contains("sq run --all") && !text.contains("blockOnKnownFailures"),
        "{text}"
    );
    vote(&c, &epoch, id.unwrap(), true);
    write(
        &c.f,
        "INSERT INTO main.test_file_keys VALUES('@id','app','pending.test.mjs','K',1,'queued')",
    );
    for _ in 0..2 {
        let (text, id) = block(offer(&c).unwrap().0);
        assert!(
            id.is_none()
                && text.contains("sq start")
                && text.contains("Stop does not hold")
                && text.contains("1 matched, 1 pending"),
            "{text}"
        );
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
    }
    write(
        &c.f,
        "UPDATE main.test_file_keys SET key='other' WHERE path='x.test.mjs'",
    );
    assert!(matches!(offer(&c), Err(Refusal::Unavailable)));
}

#[test]
#[ignore = "requires paired Node executables"]
fn private_blocked_child_clears_the_original_mark_only_after_accepted_news() {
    if crate::test_isolation::ran_in_child() {
        return;
    }
    use crate::{
        receipts::Private,
        socket::native::{Prior, Reply as Native},
    };
    let mut c = recorded("child", RED);
    c.changed();
    let scratch = c.f.service.scratch.clone();
    let settings = c.f.settings.clone();
    let _dir = std::mem::replace(&mut c.f._tmp, tempfile::tempdir().unwrap());
    drop(c);
    let open = || Private::<hooks::Continuation>::open(&scratch, &settings.root, end()).unwrap();
    let wt = squeal_store::layout::worktree_id_of_real_path(settings.root.to_str().unwrap());
    let key = Key::new(&wt, "s", "child").unwrap();
    let current = || {
        writer::snapshot(&scratch, StoreKind::Main, |tx| {
            key.resolve(tx)?.unwrap().leave_stamp(tx)
        })
        .unwrap()
    };
    for vote in [Some(false), Some(true), None, None] {
        let mut h = stop(
            "child",
            Event::SubagentStop {
                fork: false,
                active: false,
            },
        );
        h.harness = Harness::Codex;
        let mut prelude = open();
        let Native::Prelude {
            stamp: Some(stamp), ..
        } = prelude
            .with_call(&settings, &h, None, |ctx| leave(ctx, &h))
            .unwrap()
        else {
            panic!()
        };
        prelude.close().unwrap();
        let mark = current().unwrap();
        let mut owner = open();
        let (reply, pin) = owner
            .with_call(&settings, &h, None, |ctx| {
                let Break(reply) = ctx.historical_fast(&h, &Prior::Expected(stamp))? else {
                    panic!()
                };
                Ok((reply.encode()?, ctx.pins.as_ref().unwrap().1.clone()))
            })
            .unwrap();
        let (text, id) = block(Reply::decode(&reply).unwrap());
        assert!(
            text.contains("red") && text.contains("workspace not verified"),
            "{text}"
        );
        if let Some(accepted) = vote {
            let id = id.unwrap();
            let held = owner.suspend(pin, id.clone()).unwrap();
            assert!(current() == Some(mark));
            let settled = held
                .verdict(
                    &id,
                    accepted,
                    hooks::now().unwrap(),
                    end(),
                    |_, _, _, _| panic!(),
                )
                .unwrap();
            assert_eq!(settled.is_some(), accepted);
            assert!(current() == (!accepted).then_some(mark));
        } else {
            assert!(id.is_none());
            owner.close().unwrap();
            assert!(current().is_none());
        }
    }
}
