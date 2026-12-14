use super::*;

#[test]
fn private_fork_departs_without_a_leave_or_a_vote() {
    if crate::isolate_handoff() {
        return;
    }
    let tmp = repo();
    let root = tmp.path().join("repo").canonicalize().unwrap();
    let d = Daemon::init(&root);
    let scratch = d.scratch.clone();
    let child = open(&d, &root, start("child", "startup"));
    d.shutdown();
    let hook = event(
        "child",
        None,
        Event::SubagentStop {
            active: false,
            fork: true,
        },
    );
    let client = private(&scratch, &root);
    let (_, Some(stamp)) = client
        .prelude(Operation::Preflight, hook.clone(), &CANCELLED)
        .unwrap()
    else {
        panic!("expected a child")
    };
    assert!(stamp.leave.is_none());
    let answer = private(&scratch, &root)
        .admit(None, Prior::Expected(stamp), hook, &CANCELLED)
        .unwrap();
    assert!(
        matches!(answer.reply(), HookReply::Answer { report: None, answer: Answer::Silent, generation: Some(g) } if g == &child)
    );
    assert!(
        writer::snapshot(&scratch, StoreKind::Main, |tx| key(&root, "child")
            .resolve(tx))
        .unwrap()
        .is_none()
    );
}

fn child(g: Option<Generation>) -> Hook {
    Hook {
        harness: Harness::Codex,
        ..event(
            "child",
            g,
            Event::SubagentStop {
                active: true,
                fork: false,
            },
        )
    }
}

#[test]
fn delayed_active_child_keeps_the_first_leave_until_its_own_positive_vote() {
    if crate::isolate_handoff() {
        return;
    }
    let c = Case::new(
        r#"{"complexity":{"enabled":false},"stop":{"waitMs":250},"lint":{"enabled":true}}"#,
    );
    let stamp = c.register("child", Harness::Codex);
    let target = squeal_daemon::surfaces::Target {
        consumer: key(&c.root, "child").identity().clone(),
        generation: stamp.generation.clone(),
    };
    c.write(
        StoreKind::Lint,
        squeal_daemon::surfaces::seed_lint(target, now(), "sq".into()),
    );
    c.sql(StoreKind::Main, PENDING);
    c.sql(StoreKind::Main, r#"INSERT INTO meta VALUES('daemon-stopped:@id','{"at":5,"tree":null,"untilStart":true}');"#);
    c.sql(StoreKind::Lint, r#"INSERT INTO checks VALUES(1,'file.js','eslint');
 INSERT INTO states VALUES('@id',1,'fail','K','fail','F','blob',2,0,NULL,100);
 INSERT INTO transitions VALUES(NULL,'@id',1,'pass-to-fail','[{"rule":"a","message":"bad"}]','[]',2,100);"#);
    let (false, Some(left)) = c
        .client()
        .prelude(
            Operation::Leave {
                engine: None,
                expected: stamp,
            },
            child(None),
            &CANCELLED,
        )
        .unwrap()
    else {
        panic!("expected a marked child")
    };
    let prior = Prior::Expected(left.clone());
    let marked = || {
        writer::snapshot(&c.scratch, StoreKind::Main, |tx| {
            let k = key(&c.root, "child");
            let Some(pin) = k.resolve(tx)? else {
                return Ok(false);
            };
            Ok(consumers::compare_prior(
                tx,
                &k,
                Some(&pin),
                &child(Some(left.generation.clone())),
                &prior,
            )?
            .is_some())
        })
        .unwrap()
    };
    for vote in ["lost", "veto", "invalidated", "accept"] {
        let t = Instant::now();
        let offer = c
            .client()
            .admit(
                None,
                prior.clone(),
                child(Some(left.generation.clone())),
                &CANCELLED,
            )
            .unwrap_or_else(|e| panic!("{vote}: {e:?} after {:?}", t.elapsed()));
        assert!(t.elapsed() >= Duration::from_millis(240));
        assert!(offer.route() == &Route::Private);
        assert!(
            matches!(offer.reply(), HookReply::Answer {
                report: Some(_), answer: Answer::Silent, generation: Some(g)
            } if g == &left.generation),
            "{:?}",
            offer.reply().encode()
        );
        assert!(marked());
        match vote {
            "lost" => drop(offer),
            "veto" => assert!(!offer.verdict(false, &CANCELLED).unwrap()),
            "invalidated" => {
                drop(ServerGuard::acquire(&c.scratch).unwrap());
                assert!(offer.verdict(true, &CANCELLED).is_err());
            }
            _ => assert!(offer.verdict(true, &CANCELLED).unwrap()),
        }
        assert_eq!(marked(), vote != "accept");
    }
}
