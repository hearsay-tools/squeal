//! A real failure recorded before retirement. The file no longer fails on disk.
use super::super::super::history::{peer, prior, stopped};
use super::*;
use crate::{service::hooks::drive::FirstStep, socket::native::Prior};
use std::{io::Write, os::unix::net::UnixStream};

fn history(config: &str) -> Case {
    let c = Case::new(Harness::Codex, config, RED);
    c.fail();
    retire(c)
}

fn retire(c: Case) -> Case {
    c.f.service
        .unregister(&c.f.settings.root, &c.id, end())
        .unwrap();
    stopped(&c.f);
    fs::write(c.f.settings.root.join("x.test.mjs"), "").unwrap();
    c
}

fn first(c: &Case, mut h: Hook) -> Result<Reply, Refusal> {
    h.harness = c.who;
    let mut resume = None;
    loop {
        let step = peer(&c.f, &h, |ctx| {
            ctx.recorded_first(&h, &Prior::Missing, resume, || Ok(()))
        })?;
        match step {
            FirstStep::Delay(..) => panic!("settled before engine retirement"),
            FirstStep::Tree(probe, _) => {
                resume = Some(probe.outside(&c.f.service.scratch, &c.f.settings)?);
            }
            FirstStep::Done(reply) => return Ok(reply),
        }
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn sql_failure_rolls_back_before_either_side_then_admits_the_recorded_header() {
    let c = history(&format!(
        r#"{REQUIRED},"stop":{{"requireFullSuite":true,"blockOnKnownFailures":true}}"#
    ));
    c.sql(
        StoreKind::Code,
        r#"INSERT INTO meta VALUES('pass:@id','{"revision":1}');"#,
    );
    c.sql(
        StoreKind::Main,
        "CREATE TEMP TRIGGER refuse BEFORE INSERT ON main.consumer_views
        BEGIN SELECT RAISE(ABORT, 'fixture'); END;",
    );
    let failures = c.f.service.writers[0].stats().failures;
    let before = priors(&c);
    let sides = || [1, 2].map(|i| c.f.service.writers[i].stats().submitted);
    let submitted = sides();
    assert!(matches!(first(&c, long(false, 4000)), Err(Refusal::Failed)));
    assert_eq!(sides(), submitted);
    assert_eq!(priors(&c), before);
    // A real rollback discards the connection and its temporary trigger.
    assert_eq!(c.f.service.writers[0].stats().failures, failures + 1);
    let (text, id) = block(first(&c, delayed(false)).unwrap());
    assert!(id.is_none());
    assert!(
        text.contains("workspace not confirmed")
            && text.contains("sq run --all")
            && text.contains("sq why")
            && text.contains("red")
            && text.contains("sq code"),
        "{text}"
    );
    let (paid, known) = fingerprints(&c);
    assert_eq!(paid, known);
}

#[test]
#[ignore = "requires paired Node executables"]
fn lost_output_keeps_only_the_admitted_failure_paid_without_a_vote() {
    let c = history(REQUIRED);
    let reply = first(&c, delayed(false)).unwrap();
    let Reply::Answer {
        report: None,
        generation: Some(g),
        answer: Answer::Block(text),
    } = &reply
    else {
        panic!("{:?}", reply.encode())
    };
    assert!(text.as_str().unwrap().contains("sq why"));
    lose_output(&reply);
    let (paid, known) = fingerprints(&c);
    assert_eq!(paid, known);
    let next = |c: &Case| {
        let mut h = delayed(false);
        h.harness = c.who;
        let expected = prior(&c.f, &h);
        let result = peer(&c.f, &h, |ctx| ctx.historical_fast(&h, &expected)).unwrap();
        match result {
            std::ops::ControlFlow::Break(reply) => reply,
            std::ops::ControlFlow::Continue(pause) => {
                assert_eq!(pause.delay_ms(), None);
                let resume = pause.outside().unwrap();
                peer(&c.f, &h, |ctx| resume.reenter(ctx, &h))
                    .unwrap()
                    .break_value()
                    .unwrap()
            }
        }
    };
    for _ in 0..2 {
        let answer = next(&c);
        assert!(
            matches!(&answer, Reply::Answer{ generation:Some(same), report:None, answer:Answer::Silent } if same == g),
            "{:?}",
            answer.encode()
        );
    }
    // A replacement failure needs a new, authentic recorded witness.
    fs::write(
        c.f.settings.root.join("x.test.mjs"),
        RED.replace("'fail'", "'changed'"),
    )
    .unwrap();
    let c = Case {
        id: c.f.register(),
        ..c
    };
    c.handle().evidence(end()).unwrap();
    c.fail();
    c.f.service
        .unregister(&c.f.settings.root, &c.id, end())
        .unwrap();
    let (still_paid, changed) = fingerprints(&c);
    assert_eq!(paid, still_paid);
    assert_ne!(paid, changed);
    let answer = next(&c);
    assert!(
        matches!(
            answer,
            Reply::Answer {
                report: Some(_),
                ..
            }
        ),
        "{:?}",
        answer.encode()
    );
    assert_eq!(fingerprints(&c), (paid, changed));
}

#[test]
#[ignore = "requires paired Node executables"]
fn manual_overflow_pays_the_original_groups_and_code_even_if_the_host_loses_the_reply() {
    for recorded in [false, true] {
        let c = open_group(8000, "manual");
        let c = if recorded { retire(c) } else { c };
        let reply = if recorded {
            first(&c, delayed(false)).unwrap()
        } else {
            c.request(delayed(false))
        };
        lose_output(&reply);
        let (text, id) = block(reply);
        assert!(id.is_none());
        assert_eq!(text.encode_utf16().count(), 10_000);
        // The unrun y has no confirmed workspace result even on the live route.
        assert!(
            text.contains("workspace not confirmed") && text.contains("matched recorded inputs")
        );
        assert!(text.contains(&"w".repeat(8000)) && text.contains("...\n\nFull output: sq why"));
        assert!(!text.contains("Not shown") && !text.contains("FAIL  "));
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
        let (paid, known) = fingerprints(&c);
        assert_eq!(paid, known);
        let wt =
            squeal_store::layout::worktree_id_of_real_path(c.f.settings.root.to_str().unwrap());
        writer::snapshot(&c.f.service.scratch, StoreKind::Main, |tx| {
            let pin = Key::new(&wt, "s", "main")?.resolve(tx)?.unwrap();
            assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
            let groups = pin.read(tx, Slot::Groups)?;
            assert!(squeal_json::to_string(groups.stored().unwrap()).contains(&"w".repeat(8000)));
            let lines: String = tx.query_row(
                "SELECT value FROM meta WHERE key LIKE 'dev.lifecycle-lines:%'",
                [],
                |r| r.get(0),
            )?;
            assert!(lines.contains("Complexity:"));
            Ok(())
        })
        .unwrap();
        writer::snapshot(&c.f.service.scratch, StoreKind::Code, |tx| {
            assert!(
                tx.prepare("SELECT 1 FROM meta WHERE key=?")?
                    .exists([format!("dev-surface:{wt}:s:main")])?
            );
            Ok(())
        })
        .unwrap();
    }
}

fn lose_output(reply: &Reply) {
    let (mut output, reader) = UnixStream::pair().unwrap();
    drop(reader);
    assert_eq!(
        output
            .write_all(squeal_json::to_string(&reply.encode().unwrap()).as_bytes())
            .unwrap_err()
            .kind(),
        std::io::ErrorKind::BrokenPipe
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn stopped_notice_follows_the_entire_recorded_preview_without_charging() {
    let c = retire(open_group(8000, "stop"));
    let (text, id) = block(first(&c, delayed(false)).unwrap());
    assert!(id.is_none());
    let (body, notice) = text.rsplit_once('\n').unwrap();
    assert_eq!(body.encode_utf16().count(), 10_000);
    assert!(
        body.contains("workspace not confirmed") && body.contains("...\n\nFull output: sq why")
    );
    assert!(
        notice.contains("stopped by request")
            && notice.contains("y.test.mjs")
            && notice.contains("`sq start`")
    );
    assert_eq!(c.turn("main").unwrap().0.holds, 0);
}
