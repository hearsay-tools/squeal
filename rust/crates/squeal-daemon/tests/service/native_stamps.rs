//! A private owner commits the comparison evidence before the engine arrives.
use super::*;
use socket::native::Stamp;
use squeal_daemon::{consumers, receipts::Private, scratch::Scratch};

fn prelude(scratch: &Scratch, root: &Path, agent: &str, at: i64) -> Stamp {
    let private = Private::<()>::open(scratch, root, by()).unwrap();
    let (generation, turn) = writer::snapshot(scratch, StoreKind::Main, |tx| {
        let c = key(root, agent).resolve(tx)?.unwrap();
        assert_eq!(c.harness(tx)?, Harness::ClaudeCode);
        Ok((c.generation().clone(), c.turn_stamp(tx)?))
    })
    .unwrap();
    let book = private.book();
    let pin = book
        .enroll(Hook {
            harness: Harness::ClaudeCode,
            session: "s".into(),
            agent: agent.into(),
            action: generation,
        })
        .unwrap();
    let (_, stamp) = if agent == "main" {
        book.record_wait_stamped(&pin, &turn, by(), |_| Ok(true))
    } else {
        book.mark_leaving_stamped(&pin, &turn, at, by(), |_| Ok(true))
    }
    .unwrap();
    private.close().unwrap();
    stamp
}

#[test]
fn direct_slow_without_groups_is_silent_and_leaves_wait_evidence_untouched() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    open(&d, &root, start("main", "resume"));
    let c = lookup(&d, &root, "main").unwrap();
    let before = writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        consumers::preflight(tx, c.key(), Some(&c), Harness::ClaudeCode)
    })
    .unwrap()
    .unwrap();
    let admit = |d: &Daemon, id: &str, stamp| {
        send(
            d,
            settings(&root),
            Operation::Admit {
                engine: Some(id.into()),
                prior: Prior::Expected(stamp),
            },
            event("main", None, Event::StopSlow { guarded: false }),
        )
    };
    let silent = |d: &Daemon, id: &str, stamp| {
        assert!(matches!(admit(d, id, stamp), Ok(Reply::Hook {
            route: Route::Engine(actual),
            reply: HookReply::Answer { generation: Some(g), answer: Answer::Silent, report: None },
        }) if actual == id && &g == c.generation()));
    };
    let id = register(&d, &root);
    let mut stale = before.clone();
    stale.turn += 1;
    assert_eq!(admit(&d, &id, stale).err(), Some(Refusal::Conflict));
    silent(&d, &id, before.clone());
    writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        assert!(c.read(tx, consumers::Slot::StopWait)?.stored().is_none());
        Ok(())
    })
    .unwrap();
    let scratch = d.scratch.clone();
    d.shutdown();
    let recorded = prelude(&scratch, &root, "main", now());
    assert!(recorded == before);
    let d = Daemon::start(&root);
    silent(&d, &register(&d, &root), recorded);
    writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        assert!(
            c.read(tx, consumers::Slot::StopWait)?
                .waits(Harness::ClaudeCode)
        );
        Ok(())
    })
    .unwrap();
    d.shutdown();
}

#[test]
#[ignore = "requires paired Node executables"]
fn only_the_second_same_ms_leave_can_offer_and_neither_call_remarks() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let peer = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{
        "nodeTest":[{{"name":"app","node":"{peer}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}
    }}"#
    );
    fs::write(root.join("squeal.config.json"), config).unwrap();
    fs::write(
        root.join("x.test.mjs"),
        "import test from 'node:test';test('red',()=>{throw Error('fail')});",
    )
    .unwrap();
    fs::create_dir(root.join("node_modules")).unwrap();
    let d = Daemon::init(&root);
    let mut s = settings(&root);
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&s.node, None).unwrap(),
    );
    let opened = call(
        &d,
        Request::HookOpen {
            check: check(&d.scratch, &s, &start("child", "startup"), None),
            settings: s.clone(),
            hook: start("child", "startup"),
        },
    )
    .unwrap();
    let LifecycleReply::Opened(g) = LifecycleReply::decode(&opened).unwrap() else {
        panic!("expected a child")
    };
    let scratch = d.scratch.clone();
    d.shutdown();
    // It has changed something, so it is held with its news (032-900).
    let db = rusqlite::Connection::open(scratch.database(StoreKind::Main).unwrap()).unwrap();
    let rows = db.execute("DELETE FROM meta WHERE key GLOB 'reader:*'", []);
    assert_eq!(rows.unwrap(), 1);
    drop(db);
    let at = now();
    let old = prelude(&scratch, &root, "child", at);
    let latest = prelude(&scratch, &root, "child", at);
    assert!(old != latest && old.turn == latest.turn);
    let d = Daemon::start(&root);
    let reg = call(
        &d,
        Request::Register {
            settings: s.clone(),
            replace: None,
        },
    )
    .unwrap();
    let id = reg["registration"].as_str().unwrap();
    let r = root.to_str().unwrap();
    assert_eq!(d.call("refresh", &[r, id])["observation"]["fileCount"], 1);
    assert_eq!(
        d.call("request", &[r, id, "5000", "app", "x.test.mjs"])["registration"],
        id
    );
    wait(|| {
        let status = d.call("status", &[r, id]);
        let obs = &status["observation"];
        obs["notifications"].as_i64().is_some_and(|n| n > 0)
            && obs["running"].as_bool() == Some(false)
    });
    let stop = || {
        event(
            "child",
            Some(g.clone()),
            Event::SubagentStop {
                active: true,
                fork: false,
            },
        )
    };
    let admit = |stamp| {
        send(
            &d,
            s.clone(),
            Operation::Admit {
                engine: Some(id.into()),
                prior: Prior::Expected(stamp),
            },
            stop(),
        )
    };
    assert_eq!(admit(old).err(), Some(Refusal::Conflict));
    let Reply::Hook {
        reply:
            HookReply::Answer {
                report: Some(report),
                answer: Answer::Context(_),
                ..
            },
        ..
    } = admit(latest.clone()).unwrap()
    else {
        panic!("expected a held child report")
    };
    let vote = Hook {
        action: Action::Verdict {
            report,
            accepted: false,
        },
        ..stop()
    };
    call(
        &d,
        Request::Hook {
            root: root.clone(),
            registration: id.into(),
            hook: vote,
        },
    )
    .unwrap();
    let h = stop();
    // Silent contact may advance the durable turn. The original nonce, not
    // just the timestamp or generation, must still name this departure.
    writer::snapshot(&scratch, StoreKind::Main, |tx| {
        let c = key(&root, "child").resolve(tx)?.unwrap();
        assert!(c.generation() == &g);
        let mut current = consumers::preflight(tx, c.key(), Some(&c), h.harness)?.unwrap();
        current.leave = latest.leave;
        assert!(
            consumers::compare_prior(tx, c.key(), Some(&c), &h, &Prior::Expected(current))?
                .is_some()
        );
        Ok(())
    })
    .unwrap();
    d.shutdown();
}

#[test]
fn direct_slow_issues_an_engine_token_without_a_prelude_write() {
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"stop":{"requireSlowSuite":true}}"#,
    )
    .unwrap();
    let d = Daemon::init(&root);
    open(&d, &root, start("main", "resume"));
    let engine = register(&d, &root);
    let c = lookup(&d, &root, "main").unwrap();
    let prior = writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        assert!(c.read(tx, consumers::Slot::StopWait)?.stored().is_none());
        consumers::preflight(tx, c.key(), Some(&c), Harness::ClaudeCode)
    })
    .unwrap()
    .unwrap();
    let hook = event("main", None, Event::StopSlow { guarded: false });
    let op = Operation::Admit {
        engine: Some(engine.clone()),
        prior: Prior::Expected(prior),
    };
    let Reply::Hook {
        route: Route::Engine(actual),
        reply: HookReply::Pending { wait, .. },
    } = send(&d, settings(&root), op, hook.clone()).unwrap()
    else {
        panic!("expected a live wait")
    };
    assert_eq!(actual, engine);
    writer::snapshot(&d.scratch, StoreKind::Main, |tx| {
        assert!(
            c.read(tx, consumers::Slot::StopWait)?
                .waits(Harness::ClaudeCode)
        );
        Ok(())
    })
    .unwrap();
    let cancel = Request::Hook {
        root,
        registration: engine,
        hook: Hook {
            action: Action::Cancel(wait.clone()),
            ..hook
        },
    };
    assert!(
        matches!(HookReply::decode(&call(&d, cancel).unwrap()), Ok(HookReply::Cancelled(id)) if id == wait)
    );
    d.shutdown();
}
