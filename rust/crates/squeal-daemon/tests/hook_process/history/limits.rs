//! 032-251: 032-245 through the real shell. TS 0.1.811 format.assemble reserves
//! why before clipping; Stop appends status, then only Codex and Antigravity
//! capContext cut at a line if one fits. Compact JSON, no final LF, even for
//! a cut. Same display command, real node:test producer instead of TS's stub
//! math failure. Expected strings do not call production renderers.
use super::*;
use squeal_hooks::Harness::Antigravity;

const HOSTS: [Harness; 3] = [Codex, ClaudeCode, Antigravity];
const WHY: &str = "\n\nFull output: squeal why '[app] x.test.mjs > linked'";
const COUNTS: &str = "1 of 2 test files is current (run on the files as they are now), and `squeal status` counts the rest.";
const A_CUT: &str = "\nSQUEAL · cut to fit an Antigravity hook; `squeal status` has the rest.";
const X_CUT: &str = "\nSQUEAL · cut to fit a Codex hook; `squeal status` has the rest.";

// Like 245, y is keyed but not queued. Editing it after startup instead makes
// the engine queue it while SQL pending is NULL (context/proof.rs). That
// phase override disallows live confirmation even when the counts match.
fn setup(pair: &mut Pair<'_>, at: &str, width: usize) -> Live {
    let root = &pair.roots[0].path;
    let path = root.join("squeal.config.json");
    let Value::Object(mut cfg) = squeal_json::parse(&fs::read_to_string(&path).unwrap()).unwrap()
    else {
        unreachable!()
    };
    cfg.insert("checks", array![object! {
        "name"=>"w".repeat(width), "runner"=>"nodeTest", "tests"=>array!["**/y.test.mjs"], "at"=>at
    }]);
    cfg.insert("stop", object! {"waitMs"=>0,"maxHolds"=>1});
    cfg.insert("baseline", object! {"onStart"=>"lookup-only"});
    fs::write(path, to_string(&cfg.into())).unwrap();
    fs::write(root.join("bun.lock"), "{}").unwrap(); // Synthetic install evidence.
    fs::write(root.join("y.test.mjs"), "").unwrap();
    let add = [
        "add",
        ".node-version",
        "squeal.config.json",
        "bun.lock",
        "y.test.mjs",
    ];
    git(root, &add);
    git(root, &["commit", "-qm", "groups"]); // No required hold on the clean first Stop.
    let mut call = pair.native(0, Codex, "session-start", start(pair, "startup"), Capture);
    pair.launcher.wait(1, &mut call);
    pair.launcher.release();
    let out = call.finish();
    assert_eq!(out.code, 0);
    assert!(out.err.is_empty() && out.out.unwrap().is_empty());
    let d = pair.connect(1, 0);
    pair.roots[0].snapshot(&d.server, "refresh");
    remaining(pair, 0);
    d
}

fn result(pair: &Pair<'_>, d: &Live, rev: i64, failures: i64) {
    let r = &pair.roots[0];
    result_with_phase(r, d, rev, failures, Value::Null);
}

fn result_with_phase(r: &producer::Root, d: &Live, rev: i64, failures: i64, phase: Value) {
    let v = r.until(&d.server, |v| {
        v["observation"]["revision"] == rev
            && v["files"].as_array().unwrap().iter().any(|f| {
                f["path"] == "x.test.mjs"
                    && f["current"].as_bool() == Some(true)
                    && f["known"]["revision"] == rev
                    // A failure is run once more, and that run stores its own load.
                    && f["looksAgain"].as_bool().is_none()
            })
    });
    let files = v["files"].as_array().unwrap();
    assert_eq!(files.len(), 2);
    let file = |path: &str| files.iter().find(|f| f["path"] == path).unwrap();
    let x = &file("x.test.mjs")["known"];
    assert!(
        x["runId"]
            .as_str()
            .unwrap()
            .starts_with(&format!("{}-", r.reg))
    );
    assert_eq!(x["fail"], failures);
    assert_eq!(x["pass"], 2 - failures);
    let y = file("y.test.mjs");
    assert!(y["key"].as_str().is_some() && y["phase"] == phase && y["known"].is_null());
}

fn event(pair: &Pair<'_>, h: Harness, session: &str) -> Value {
    let cwd = pair.roots[0].name();
    if h == Antigravity {
        object! {
            "conversationId" => session,
            "hookEventName" => "Stop",
            "cwd" => cwd
        }
    } else {
        inputs::event(session, "Stop", cwd)
    }
}

#[track_caller]
fn stop(pair: &Pair<'_>, h: Harness, session: &str, reason: &str, policy: bool) {
    stop_input(pair, h, session, event(pair, h, session), reason, policy);
}

#[track_caller]
fn stop_input(
    pair: &Pair<'_>,
    h: Harness,
    session: &str,
    input: Value,
    reason: &str,
    policy: bool,
) {
    let start = std::time::Instant::now();
    let out = pair.native(0, h, "stop", input, Capture).finish();
    assert_eq!((out.code, out.err), (0, String::new()));
    let expected = if reason.is_empty() {
        String::new()
    } else if h == ClaudeCode && !policy {
        context("Stop", reason)
    } else {
        let decision = if h == Antigravity {
            "continue"
        } else {
            "block"
        };
        to_string(&object! {"decision"=>decision,"reason"=>reason})
    };
    let actual = out.out.unwrap();
    assert_eq!(
        actual.len(),
        expected.len(),
        "{session} after {:?}",
        start.elapsed()
    );
    assert_eq!(actual, expected, "{session}");
}

fn pin(pair: &Pair<'_>, h: Harness, session: &str) -> Pin {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let pin = pair.key(0, session, "main").resolve(tx)?.unwrap();
        assert_eq!(pin.harness(tx)?, h);
        Ok(pin)
    })
    .unwrap()
}

fn state(pair: &Pair<'_>, pin: &Pin, outcome: Outcome, holds: i64, idle: bool) -> Option<i64> {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let key = pin.key().identity();
        let row = consumers::candidates(tx, &key.worktree_id)?
            .into_iter()
            .find(|c| c.pin == *pin)
            .unwrap();
        assert!(context::owed(tx, pin)?.is_none());
        assert!(pin.read(tx, Slot::RegistrationOwed)?.stored().is_none());
        let turn = pin.turn(tx)?;
        assert_eq!(
            (turn.holds, turn.idle.is_some()),
            (holds, idle),
            "{}",
            key.session_id
        );
        let (id, fingerprint): (i64, Option<String>) = tx.query_row(
            "SELECT check_id,fingerprint FROM known_states JOIN checks ON checks.id=check_id
             WHERE worktree_id=? AND test_path='x.test.mjs' AND full_name='linked'",
            [&key.worktree_id],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        let heard = pin.view(tx)?.told(id).unwrap();
        assert_eq!(heard.outcome, outcome);
        if outcome == Outcome::Fail {
            // After recovery SQL is already PASS but the consumer still knows FAIL.
            assert!(heard.fingerprint.is_some());
            if fingerprint.is_some() {
                assert_eq!(heard.fingerprint, fingerprint);
            }
        }
        Ok(row.last_delivered_at)
    })
    .unwrap()
}

fn compact(pair: &Pair<'_>, head: &str, rev: i64, observed: &str) -> String {
    let name = "w".repeat(8000);
    let origin = attribution::recorded_here(pair, rev);
    format!("{head}
1 test file; 1 not run at revision {rev} (not queued); `squeal run {name} --wait 60000` runs it now and waits for its result.

FAIL  [app] x.test.mjs > linked
      fixed diagnostic
      at x.test.mjs:26:33
      {observed}{origin}{WHY}")
}

// D15: TS clips inside the second copy of w*8000 and loses FAIL and Not shown.
// 234 keeps the command once, then the whole diagnostic or an explicit count.
// If even Brief cannot fit, TS's preview loses the notice but retains why.
fn first(pair: &Pair<'_>, width: usize, h: Harness) -> String {
    let intro = "SQUEAL · registered at revision 1\nRevision 1 (changed helper.mjs).\nKnown failures: 1 (1 test);";
    let head = format!("{intro} {COUNTS}");
    if h == Codex {
        return head + X_CUT;
    }
    let name = "w".repeat(width);
    match width {
        8000 => compact(pair, &head, 1, ""),
        9550 => format!("{intro} 1/2 test files current (run on the files as they are now).
1 manual test file not run at revision 1 (not queued). Run and wait: `squeal run {name} --wait 60000`.

Omitted failures: 1 (1 test).

See `squeal status`.{WHY}"),
        10000 => format!("{head}\n{}...{WHY}", "w".repeat(9747)),
        _ => unreachable!(),
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn oversized_first_failure() {
    for width in [8000, 9550, 10000] {
        fixture::with_clone(|pair| {
            let d = setup(pair, "manual", width);
            pair.roots[0].edit("broken", "first");
            result(pair, &d, 1, 1);
            for h in HOSTS {
                stop(pair, h, h.name(), &first(pair, width, h), false);
                let c = pin(pair, h, h.name());
                assert_eq!(state(pair, &c, Outcome::Fail, 0, false), None);
            }
            lost_live(pair, 0, Codex, "stop", event(pair, Codex, "broken"));
            let c = pin(pair, Codex, "broken");
            assert_eq!(state(pair, &c, Outcome::Fail, 0, false), None);
            for _ in 0..2 {
                stop(pair, Codex, "broken", "", false);
                assert_eq!(state(pair, &c, Outcome::Fail, 0, true), None);
            }
            pair.shutdown(d);
        });
    }
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn live_only_queue_prevents_confirmation_of_the_first_seed() {
    fixture::with_clone(|pair| {
        let d = setup(pair, "manual", 8000);
        let root = &pair.roots[0];
        fs::write(root.path.join("y.test.mjs"), "// queue").unwrap();
        root.until(&d.server, |v| v["observation"]["revision"] == 1);
        root.edit("broken", "queued");
        result_with_phase(root, &d, 2, 1, "queued".into());
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            let pending: Option<String> = tx.query_row(
                "SELECT pending FROM test_file_keys WHERE path='y.test.mjs'",
                [],
                |r| r.get(0),
            )?;
            assert_eq!(pending, None);
            Ok(())
        })
        .unwrap();
        let head = "SQUEAL · registered at revision 2
Recorded at revision 2; workspace not confirmed.
Revision 2 (changed helper.mjs).
Known failures: 1 (1 test); 1 of 2 test files matched recorded inputs, and `squeal status` counts the rest.
Recorded tiers: “current” means matched recorded inputs. Revisions show when results were observed.";
        // The seed cannot know the queue, and here the file is queued (032-575).
        let body = compact(pair, head, 2, "observed at revision 2. ").replace(" (not queued)", "");
        let cut = format!("{head}{X_CUT}");
        for h in HOSTS {
            stop(
                pair,
                h,
                h.name(),
                if h == Codex { &cut } else { &body },
                false,
            );
            let c = pin(pair, h, h.name());
            assert_eq!(state(pair, &c, Outcome::Fail, 0, false), None);
        }
        pair.shutdown(d);
    });
}

const WAIT: &str = ", and Stop waits up to 2 min for them";

// 245: the same 7906 w's, whether there was a delta or only a policy decision.
fn block(h: Harness, rev: i64, body: &str, width: usize) -> String {
    if h == Codex {
        return format!("Squeal policy checks puts the {}{X_CUT}", "w".repeat(7906));
    }
    let g = "w".repeat(width);
    format!("Squeal policy checks puts the {g} group at stop and 1 {g} test file is not current at revision {rev}: y.test.mjs. `squeal run {g} --wait` runs them and waits for their results.
This is Stop's last hold this turn: no later Stop in it waits for the {g} group, and `squeal run {g} --wait` runs it and waits for its results.\n\n{body}")
}

fn policy(h: Harness, width: usize) -> String {
    if h == Antigravity {
        return String::new(); // Its waiting entry owns the hold.
    }
    let g = "w".repeat(width);
    let status = format!("SQUEAL · status at revision 1
Revision 1 (changed helper.mjs).
Known failures: 0; {COUNTS}
{g}: 1 test file; 1 not run at revision 1. Squeal has not queued them{WAIT}; `squeal run {g} --wait 60000` runs it now and waits for its result.");
    block(h, 1, &status, width)
}

fn delta(h: Harness, required: bool, rev: i64) -> String {
    let head = format!(
        "SQUEAL · 1 check changed (1 test) at revision {rev}\nRevision {rev} (changed helper.mjs)."
    );
    let body = if h == ClaudeCode {
        let wait = if required { WAIT } else { "" };
        let (why, failures) = if rev == 2 {
            (WHY, "1 ([app] x.test.mjs > linked)")
        } else {
            ("", "0")
        };
        let tier = format!(
            "{head}\n{}: 1 test file; 1 not run at revision {rev}. Squeal has not queued them{wait}; `squeal run ",
            "w".repeat(8000)
        );
        let visible = 10000 - tier.encode_utf16().count() - 3 - why.encode_utf16().count();
        format!(
            "{tier}{}...{why}\nKnown failures: {failures}; {COUNTS}",
            "w".repeat(visible)
        )
    } else {
        head + if h == Codex { X_CUT } else { A_CUT }
    };
    if required && rev == 2 && h != Antigravity {
        block(h, rev, &body, 8000)
    } else {
        body
    }
}

fn passes(pair: &Pair<'_>, d: &Live) {
    let r = &pair.roots[0];
    producer::invoke(
        &r.path,
        "request",
        &[&d.server.id, r.name(), &r.reg, "5000", "app", "x.test.mjs"],
        "",
        0,
    );
    result(pair, d, 0, 0);
}

fn register(pair: &Pair<'_>, h: Harness, session: &str) -> Pin {
    stop(pair, h, session, "", false);
    let c = pin(pair, h, session);
    assert_eq!(state(pair, &c, Outcome::Pass, 0, true), None);
    c
}

fn accept(pair: &Pair<'_>, h: Harness, c: &Pin, holds: i64, answer: &str) {
    let s = &c.key().identity().session_id;
    lost_live(pair, 0, h, "stop", event(pair, h, s));
    assert_eq!(state(pair, c, Outcome::Pass, 0, true), None);
    stop(pair, h, s, answer, holds == 1);
    let paid = state(pair, c, Outcome::Fail, holds, false).unwrap();
    stop(pair, h, s, "", false);
    assert_eq!(state(pair, c, Outcome::Fail, holds, true), Some(paid));
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn registered_delta_needs_a_vote_but_policy_alone_spends_before_output() {
    for required in [false, true] {
        fixture::with_clone(|pair| {
            let d = setup(pair, if required { "stop" } else { "manual" }, 8000);
            passes(pair, &d);
            let listeners = HOSTS.map(|h| (h, register(pair, h, h.name())));
            let policy_only = required.then(|| {
                let only = HOSTS.map(|h| (h, register(pair, h, &format!("only-{}", h.name()))));
                (only, register(pair, Codex, "broken"))
            });
            pair.roots[0].edit("good", "first edit");
            result(pair, &d, 1, 0);
            if let Some((only, c)) = policy_only {
                for (h, p) in only {
                    stop(
                        pair,
                        h,
                        &p.key().identity().session_id,
                        &policy(h, 8000),
                        true,
                    );
                    let idle = h == Antigravity;
                    assert_eq!(state(pair, &p, Outcome::Pass, i64::from(!idle), idle), None);
                }
                lost_live(pair, 0, Codex, "stop", event(pair, Codex, "broken"));
                assert_eq!(state(pair, &c, Outcome::Pass, 1, false), None);
                stop(pair, Codex, "broken", "", false);
                assert_eq!(state(pair, &c, Outcome::Pass, 1, true), None);
            }
            pair.roots[0].edit("broken", "failure");
            result(pair, &d, 2, 1);
            for (h, c) in &listeners {
                let holds = i64::from(required && *h != Antigravity);
                accept(pair, *h, c, holds, &delta(*h, required, 2));
            }
            pair.roots[0].edit("good", "recovery");
            result(pair, &d, 3, 0);
            for (h, c) in listeners {
                let holds = i64::from(required && h != Antigravity);
                let before = state(pair, &c, Outcome::Fail, holds, true).unwrap();
                stop(pair, h, h.name(), &delta(h, required, 3), false);
                assert!(state(pair, &c, Outcome::Pass, holds, false).unwrap() > before);
            }
            pair.shutdown(d);
        });
    }
}

// 032-210 D15: unlike TS retained current validity, history marks the test stale
// and appends recorded matches. Only the oversized tier below them is cut.
const STALE: &str = "SQUEAL · 1 check changed (1 test) at revision 2
Revision 2 (changed helper.mjs): The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one; results are as of revision 2.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 2, stale
      fixed diagnostic
      at x.test.mjs:26:33
      its imports include files changed here since this session started: helper.mjs

Full output: squeal why '[app] x.test.mjs > linked'
Recorded at revision 2; workspace not verified.
Recorded failures: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 2).
Checks (excluding setup): 2 matched, 0 pending, 0 stale, 0 unknown. File-level subset: 1 matched, 0 pending, 0 stale, 0 unknown. Listed test files: 1 matched, 0 pending, 0 stale, 1 unknown. `squeal status` shows details.";

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn stopped_status_keeps_stale_attribution_before_the_cut() {
    fixture::with_clone(|pair| {
        let d = setup(pair, "manual", 8000);
        passes(pair, &d);
        let listeners = HOSTS.map(|h| (h, register(pair, h, h.name())));
        pair.roots[0].edit("good", "first edit");
        result(pair, &d, 1, 0);
        pair.roots[0].edit("broken", "failure");
        result(pair, &d, 2, 1);
        without_engine(pair, d, false, |pair| {
            pair.roots[0].edit("good", "unobserved");
            // Exclusive private until-start file (130), only after shutdown.
            let mark = registration::mark(pair, listeners[0].1.key());
            let g = "w".repeat(8000);
            let tier = format!(
                "\n{g}: 1 test file listed; 0 pending. Scheduled only on request; `squeal run {g} --wait 60000` waits for results."
            );
            for (h, c) in listeners {
                let tail = match h {
                    Codex => X_CUT,
                    Antigravity => A_CUT,
                    ClaudeCode => &tier,
                    _ => unreachable!(),
                };
                accept(pair, h, &c, 0, &format!("{STALE}{tail}"));
            }
            mark.close().unwrap();
        });
    });
}

#[test]
#[ignore = "needs both explicit Node pins and Linux subreaper"]
fn active_and_inactive_required_policy_crosses_display_and_wire_limits() {
    // The full 155k fixture can exceed the native two-second process
    // deadline in debug. Keep the byte edge in the debug service tests;
    // run this exact process proof in release without changing the clock.
    let mut widths = vec![10001];
    if !cfg!(debug_assertions) {
        widths.push(155000);
    }
    if std::env::var_os("SQUEAL_REAL_HOSTS").is_some() {
        widths.extend([8000, 8001, 9550, 9551, 10000]);
    }
    for width in widths {
        fixture::with_clone(|pair| {
            let d = setup(pair, "stop", width);
            passes(pair, &d);
            let listeners = HOSTS.map(|h| {
                (
                    h,
                    [false, true]
                        .map(|active| register(pair, h, &format!("{}-{active}", h.name()))),
                )
            });
            let lost = register(pair, Codex, "lost");
            let combined = register(pair, Codex, "combined");
            pair.roots[0].edit("good", "first edit");
            result(pair, &d, 1, 0);
            for (h, pins) in listeners {
                for (active, c) in [false, true].into_iter().zip(pins) {
                    let session = &c.key().identity().session_id;
                    let Value::Object(mut input) = event(pair, h, session) else {
                        unreachable!()
                    };
                    input.insert(
                        if h == Antigravity {
                            "continuationActive"
                        } else {
                            "stop_hook_active"
                        },
                        active,
                    );
                    let refused = h == ClaudeCode && width == 155000;
                    let expected = if refused {
                        String::new()
                    } else {
                        policy(h, width)
                    };
                    stop_input(pair, h, session, input.into(), &expected, true);
                    if !active {
                        eprintln!(
                            "{width}/{session}: {} units",
                            expected.encode_utf16().count()
                        );
                    }
                    let hold = i64::from(!expected.is_empty());
                    assert_eq!(
                        state(
                            pair,
                            &c,
                            Outcome::Pass,
                            hold,
                            h == Antigravity || (h == Codex && active)
                        ),
                        None
                    );
                    stop(pair, h, session, "", false);
                    assert_eq!(state(pair, &c, Outcome::Pass, hold, !refused), None);
                }
            }
            lost_live(pair, 0, Codex, "stop", event(pair, Codex, "lost"));
            assert_eq!(state(pair, &lost, Outcome::Pass, 1, false), None);
            stop(pair, Codex, "lost", "", false);
            pair.roots[0].edit("broken", "failure");
            result(pair, &d, 2, 1);
            accept(pair, Codex, &combined, 1, &policy(Codex, width));
            pair.shutdown(d);
        });
    }
}
