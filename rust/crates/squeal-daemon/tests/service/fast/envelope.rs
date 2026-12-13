use super::policy::{block, delayed};
use super::*;

fn long(active: bool, units: usize) -> Hook {
    let mut hook = delayed(active);
    let Action::Prepare(p) = &mut hook.action else {
        unreachable!()
    };
    p.command = "x".repeat(units).into();
    hook
}

#[test]
#[ignore = "requires paired Node executables"]
fn policy_overflow_cannot_spend_the_only_hold() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    c.open("main");
    assert_eq!(c.refused(long(true, 4000)), Refusal::TooLarge);
    assert_eq!(c.turn("main").unwrap().0.holds, 0);
    let (text, id) = block(c.request(delayed(true)));
    assert!(text.contains("sq run suite --wait") && text.contains("last hold"));
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn combined_overflow_and_lost_vote_leave_both_news_and_count_owed() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    // Request just x. The still-open y holds while x supplies untold news.
    fs::write(c.f.settings.root.join("y.test.mjs"), "").unwrap();
    let h = c.handle();
    h.evidence(end()).unwrap();
    c.open("main");
    h.request(
        vec![squeal_store::repos::TestFileRef {
            project: "app".into(),
            path: "x.test.mjs".into(),
        }],
        1000,
        end(),
    )
    .unwrap();
    wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    assert_eq!(c.refused(long(false, 3000)), Refusal::TooLarge);
    for accepted in [false, true] {
        let (text, id) = block(c.request(delayed(false)));
        assert!(text.contains("y.test.mjs") && text.contains("last hold"));
        assert!(text.contains("red") && text.contains("sq why"));
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
        c.vote("main", id.unwrap(), accepted);
        assert_eq!(c.turn("main").unwrap().0.holds, i64::from(accepted));
    }
    for _ in 0..2 {
        assert!(matches!(
            c.main(false),
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_policy_overflow_does_not_open_or_spend_the_only_hold() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    let before = c.f.service.writers[0].stats().failures;
    assert_eq!(c.refused(long(false, 4000)), Refusal::Failed);
    assert_eq!(c.f.service.writers[0].stats().failures, before);
    assert!(c.turn("main").is_none());
    let (text, id) = block(c.request(delayed(false)));
    assert!(text.contains("sq run suite --wait") && text.contains("last hold"));
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
}

fn priors(c: &Case) -> [Vec<(String, String)>; 3] {
    [StoreKind::Main, StoreKind::Code, StoreKind::Lint].map(|kind| {
        writer::snapshot(&c.f.service.scratch, kind, |tx| {
            if kind == StoreKind::Main {
                let empty: bool = tx.query_row(
                    "SELECT NOT EXISTS(SELECT 1 FROM consumers)
                     AND NOT EXISTS(SELECT 1 FROM consumer_views)",
                    [],
                    |r| r.get(0),
                )?;
                assert!(empty);
            }
            // A Fresh cut itself advances the engine's closure ledger. It
            // is not a consumer or delivery prior. Compare all other slots.
            let query = if kind == StoreKind::Main {
                "SELECT key,value FROM meta WHERE key != 'closure-writes'
                 AND key NOT LIKE 'dev.ledger.%' ORDER BY key"
            } else {
                "SELECT key,value FROM meta ORDER BY key"
            };
            tx.prepare(query)?
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
                .collect()
        })
        .unwrap()
    })
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_combined_overflow_preserves_main_and_side_priors_until_admitted() {
    let config = format!(r#"{REQUIRED},"stop":{{"requireFullSuite":true}}"#);
    let c = Case::new(Harness::Codex, &config, RED);
    c.fail();
    c.sql(
        StoreKind::Code,
        r#"INSERT INTO meta VALUES('pass:@id','{"revision":1}');"#,
    );
    // D15: TS 0.1.811 caps a paid 8,001-unit Codex body, losing the why
    // action (research/wave-7-envelope.md). Refuse an irreducible overflow
    // before payment instead. No clipped action or replacement warning.
    let before = priors(&c);
    let failures = c.f.service.writers[0].stats().failures;
    assert_eq!(c.refused(long(false, 4000)), Refusal::Failed);
    assert_eq!(c.f.service.writers[0].stats().failures, failures);
    assert_eq!(priors(&c), before);
    let (text, id) = block(c.request(delayed(false)));
    assert!(id.is_none());
    assert!(
        text.contains("sq run --all") && text.contains("red") && text.contains("sq why"),
        "{text}"
    );
    assert!(text.contains("sq code"), "{text}");
    assert!(!text.contains("Lint: linting"));
}

fn fingerprints(c: &Case) -> (String, String) {
    writer::snapshot(&c.f.service.scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT v.fingerprint,k.fingerprint FROM consumer_views v
             JOIN known_states k USING(worktree_id,check_id)
             WHERE v.outcome='fail' AND k.outcome='fail'",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
    })
    .unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_paid_loss_is_quiet_twice_then_a_new_fingerprint_needs_a_vote() {
    use std::{io::Write, os::unix::net::UnixStream};
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    c.fail();
    let reply = c.main(false);
    let Reply::Answer {
        report: None,
        answer: Answer::Context(text),
        generation: Some(g),
    } = &reply
    else {
        panic!("expected a paid registration")
    };
    assert!(text.as_str().unwrap().contains("sq why"));
    let (mut output, peer) = UnixStream::pair().unwrap();
    drop(peer);
    let encoded = squeal_json::to_string(&reply.encode().unwrap());
    assert_eq!(
        output.write_all(encoded.as_bytes()).unwrap_err().kind(),
        std::io::ErrorKind::BrokenPipe
    );
    let (paid, known) = fingerprints(&c);
    assert_eq!(paid, known);
    let quiet = || {
        for _ in 0..2 {
            assert!(matches!(c.request(prepare("main", None)), Reply::Answer {
                report: None, answer: Answer::Silent, generation: Some(same)
            } if &same == g));
        }
    };
    quiet();
    let h = c.handle();
    fs::write(
        c.f.settings.root.join("x.test.mjs"),
        RED.replace("'fail'", "'different'"),
    )
    .unwrap();
    h.evidence(end()).unwrap();
    let before = h.last().unwrap().notifications;
    h.request_groups(&["suite"], end()).unwrap();
    wait(|| {
        h.last()
            .is_ok_and(|o| o.notifications > before && !o.running)
    });
    let (still_paid, next) = fingerprints(&c);
    assert_eq!(still_paid, paid);
    assert_ne!(paid, next);
    let Reply::Answer {
        report: Some(id),
        answer: Answer::Context(text),
        generation: Some(same),
    } = c.main(false)
    else {
        panic!("expected a new failure delta")
    };
    assert!(&same == g);
    assert!(text.as_str().unwrap().contains("different"));
    assert_eq!(fingerprints(&c).0, paid);
    c.vote("main", id, true);
    assert_eq!(fingerprints(&c).0, next);
    quiet();
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_clean_head_exempts_open_groups_and_hands_off_without_counting() {
    let c = Case::new(Harness::ClaudeCode, REQUIRED, RED);
    let root = &c.f.settings.root;
    repo::git(root, &["add", "squeal.config.json", "x.test.mjs"]);
    repo::git(
        root,
        &[
            "-c",
            "user.email=t@example.org",
            "-c",
            "user.name=T",
            "commit",
            "-qm",
            "suite",
        ],
    );
    c.handle().evidence(end()).unwrap();
    let reply = c.main(false);
    assert!(
        matches!(
            reply,
            Reply::Answer {
                report: None,
                generation: Some(_),
                answer: Answer::Silent
            }
        ),
        "{:?}",
        reply.encode()
    );
    let (turn, _) = c.turn("main").unwrap();
    assert_eq!(turn.holds, 0);
    assert!(turn.idle.unwrap().handoff_at.is_some());
}

#[path = "first_recorded_delivery.rs"]
mod first_recorded_delivery;
