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

// 245: the first line alone fills Codex's display. Both decisions must
// reach the shell with this same prefix and the rest of the original frame.
fn registered() -> Case {
    Case::new(
        Harness::Codex,
        &REQUIRED.replace("suite", &"w".repeat(8000)),
        RED,
    )
}

fn body(text: &str) -> &str {
    let (reason, body) = text.split_once("\n\n").unwrap();
    let name = "w".repeat(8000);
    assert!(reason.starts_with(&format!(
        "Squeal policy checks puts the {name} group at stop"
    )));
    assert!(reason.contains("last hold") && reason.contains(&format!(" run {name} --wait`")));
    assert!(!text.contains("cut to fit"));
    body
}

#[test]
#[ignore = "requires paired Node executables"]
fn registered_policy_overflow_spends_once_before_output() {
    let c = registered();
    c.open("main");
    let (text, id) = block(c.request(delayed(false)));
    let status = body(&text);
    assert!(status.starts_with("SQUEAL · status at revision "));
    assert!(status.contains(&format!("`sq run {} --wait 60000`", "w".repeat(8000))));
    assert!(id.is_none());
    drop(text); // Lost output: no vote and no second hold.
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    assert!(matches!(
        c.request(delayed(false)),
        Reply::Answer {
            report: None,
            answer: Answer::Silent,
            ..
        }
    ));

    // The full policy exceeds the envelope. Codex still receives its bounded decision.
    let policy = REQUIRED.replace("suite", &"w".repeat(155_000));
    let huge = Case::new(Harness::Codex, &policy, RED);
    huge.open("main");
    let (text, id) = block(huge.request(delayed(false)));
    assert!(id.is_none());
    assert_eq!(text.encode_utf16().count(), 8000);
    assert!(text.ends_with("\nSQUEAL · cut to fit a Codex hook; `sq status` has the rest."));
    assert_eq!(huge.turn("main").unwrap().0.holds, 1);
    let claude = Case::new(Harness::ClaudeCode, &policy, RED);
    claude.open("main");
    assert_eq!(claude.refused(delayed(false)), Refusal::TooLarge);
    assert_eq!(claude.turn("main").unwrap().0.holds, 0);
}

#[test]
#[ignore = "requires paired Node executables"]
fn combined_overflow_and_lost_vote_leave_both_news_and_count_owed() {
    combined(8000);
    combined(210_000);
}

// List y before registration so it stays unrequested. Creating it after
// registration schedules an edit run, and even an empty file can pass.
fn with_open_y(s: &mut Settings) {
    fs::write(s.root.join("y.test.mjs"), "").unwrap();
}

fn combined(width: usize) {
    let c = Case::configure(
        Harness::Codex,
        &REQUIRED.replace("suite", &"w".repeat(width)),
        RED,
        with_open_y,
    );
    // Request just x. The still-open y holds while x supplies untold news.
    let h = c.handle();
    h.evidence(end()).unwrap();
    // A first complexity count after the open is owed news of its own.
    wait(|| {
        let sql = "SELECT count(*) FROM meta WHERE key LIKE 'recount:%'";
        let counted = |tx: &rusqlite::Transaction<'_>| tx.query_row(sql, [], |r| r.get(0));
        writer::snapshot(&c.f.service.scratch, StoreKind::Code, counted).is_ok_and(|n: i64| n > 0)
    });
    c.open("main");
    // Watch delivery can invalidate even a fresh inventory. Only this
    // exact refusal precedes enqueue and promotion; never retry a lost reply.
    let by = end();
    wait(|| {
        let inventory = h.evidence(by).unwrap();
        if !inventory.fresh || !inventory.files.iter().any(|f| f.path == "y.test.mjs") {
            return false;
        }
        let x = squeal_store::repos::TestFileRef::new("app", "x.test.mjs");
        match h.request(vec![x], 1000, by) {
            Ok(()) => true,
            // 032-350: request_local now returns Busy before admission.
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => false,
            Err(e) => panic!("request x at width {width}: {e}"),
        }
    });
    wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));

    let paid = || {
        writer::snapshot(&c.f.service.scratch, StoreKind::Main, |tx| {
            tx.query_row(
                "SELECT count(*) FROM consumer_views WHERE outcome='fail'",
                [],
                |r| r.get::<_, i64>(0),
            )
        })
        .unwrap()
    };
    let offer = |hook, command: &str, accepted| {
        let (text, id) = block(c.request(hook));
        if width == 210_000 {
            assert_eq!(text.encode_utf16().count(), 8000);
            assert_eq!(text.matches("cut to fit").count(), 1);
        } else {
            assert!(text.contains("y.test.mjs"));
            let (delta, status) = body(&text).split_once("\nKnown failures:").unwrap();
            assert_eq!(delta.encode_utf16().count(), 10_000);
            assert!(delta.starts_with("SQUEAL · 1 check changed (1 test) at revision "));
            assert!(delta.contains(&format!("...\n\nFull output: {command} why ")));
            assert!(status.starts_with(" 1 (") && status.contains("red"));
        }
        assert_eq!(paid(), 0);
        assert_eq!(c.turn("main").unwrap().0.holds, 0);
        c.vote("main", id.unwrap(), accepted);
        assert_eq!(paid(), i64::from(accepted));
        assert_eq!(c.turn("main").unwrap().0.holds, i64::from(accepted));
        text
    };
    if width == 8000 {
        offer(long(false, 8001), &"x".repeat(8001), false);
    }
    let rejected = offer(delayed(false), "sq", false);
    let accepted = offer(delayed(false), "sq", true);
    assert!(rejected == accepted);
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
fn first_policy_overflow_counts_once_before_the_host_cut() {
    let c = Case::new(Harness::Codex, REQUIRED, RED);
    let before = c.f.service.writers[0].stats().failures;
    let (text, id) = block(c.request(long(false, 4000)));
    assert_eq!(c.f.service.writers[0].stats().failures, before);
    assert!(text.len() > 8000 && !text.contains("cut to fit"));
    assert!(text.contains(&format!("{} run suite --wait", "x".repeat(4000))));
    assert!(text.contains("last hold") && text.contains("SQUEAL · status"));
    assert!(id.is_none());
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    for _ in 0..2 {
        assert!(matches!(
            c.request(delayed(false)),
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
    }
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

fn open_group(n: usize, at: &str) -> Case {
    let name = "w".repeat(n);
    let checks = format!(
        r#""checks":[
        {{"name":"suite","runner":"nodeTest","tests":["**/x.test.mjs"],"at":"stop"}},
        {{"name":"{name}","runner":"nodeTest","tests":["**/y.test.mjs"],"at":"{at}"}}
    ]"#
    );
    let c = if at == "manual" {
        // A manual group needs an edit to queue y but never runs it.
        let c = Case::new(Harness::Codex, &checks, RED);
        fs::write(c.f.settings.root.join("y.test.mjs"), "").unwrap();
        c
    } else {
        Case::configure(Harness::Codex, &checks, RED, with_open_y)
    };
    c.handle().evidence(end()).unwrap();
    c.fail();
    c.wait_code();
    c
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_combined_wire_overflow_preserves_main_and_side_priors() {
    // Five copies in the reason and last-hold advice plus the long commands
    // exceed 1 MiB. The same seed fits with a short command.
    let mut c = open_group(205_000, "stop");
    c.who = Harness::ClaudeCode;
    let before = priors(&c);
    let failures = c.f.service.writers[0].stats().failures;
    let sides = || [1, 2].map(|i| c.f.service.writers[i].stats().submitted);
    let submitted = sides();
    assert_eq!(c.refused(long(false, 8001)), Refusal::Failed);
    assert_eq!(c.f.service.writers[0].stats().failures, failures);
    assert_eq!(sides(), submitted);
    assert_eq!(priors(&c), before);
    let (text, id) = block(c.request(delayed(false)));
    assert!(id.is_none() && text.len() > 5 * 205_000 && text.contains("last hold"));
    // The status has no room for a sixth copy: it says so, and does not cut
    // the failure off (032-665).
    let (reason, status) = text.split_once("\n\nSQUEAL · registered").unwrap();
    assert_eq!(reason.matches(&"w".repeat(205_000)).count(), 5);
    assert!(status.len() < 10_000 && status.contains("Not shown, too long: 1 part"));
    assert!(status.contains("FAIL  [app] x.test.mjs > red"));
    assert!(status.contains("\n\nFull output: sq why"));
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    let (paid, known) = fingerprints(&c);
    assert_eq!(paid, known);
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_over_wire_policy_pays_the_complete_registration_before_output() {
    let c = open_group(210_000, "stop");
    let (text, id) = block(c.request(delayed(false)));
    assert!(id.is_none());
    assert_eq!(text.encode_utf16().count(), 8000);
    assert_eq!(text.matches("cut to fit").count(), 1);
    assert_eq!(c.turn("main").unwrap().0.holds, 1);
    let (paid, known) = fingerprints(&c);
    assert_eq!(paid, known);
}

#[test]
#[ignore = "requires paired Node executables"]
fn first_combined_overflow_preserves_policy_and_seed_before_the_host_cut() {
    let config = format!(r#"{REQUIRED},"stop":{{"requireFullSuite":true}}"#);
    for (n, command) in [(2, "sq".to_owned()), (4000, "x".repeat(4000))] {
        let c = Case::new(Harness::Codex, &config, RED);
        c.fail();
        c.wait_code();
        let hook = if n == 2 {
            delayed(false)
        } else {
            long(false, n)
        };
        let (text, id) = block(c.request(hook));
        assert!(id.is_none());
        assert!(text.contains(&format!("{command} run --all")) && text.contains("red"));
        assert!(text.contains(&format!("{command} why")));
        assert!(text.contains(&format!("{command} code")));
        assert!(!text.contains("Lint: linting") && !text.contains("cut to fit"));
        let (paid, known) = fingerprints(&c);
        assert_eq!(paid, known);
    }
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
    // macOS can tell of the edit only now. Then the engine says: ask again.
    wait(|| match h.request_groups(&["suite"], end()) {
        Err(e) if cfg!(target_os = "macos") && e.kind() == std::io::ErrorKind::WouldBlock => {
            eprintln!("the group: asked again");
            false
        }
        result => {
            result.unwrap();
            true
        }
    });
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
