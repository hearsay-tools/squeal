//! 032-251: 032-245 through the real shell. TS 0.1.811 format.assemble reserves
//! why before clipping; Stop appends status, then only Codex and Antigravity
//! capContext cut at a line. Compact JSON, no final LF, even for a cut.
use super::*;
use squeal_hooks::Harness::Antigravity;

const HOSTS: [Harness; 3] = [Codex, ClaudeCode, Antigravity];
const WHY: &str = "\n\nFull output: squeal why '[app] x.test.mjs > linked'";
const COUNTS: &str = "1 of 2 test files is current (run on the files as they are now), and `squeal status` counts the rest.";
const X_CUT: &str = "\nSQUEAL · cut to fit a Codex hook; `squeal status` has the rest.";

// Like 245, y is keyed but not queued. Adding it after startup instead makes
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
    git(
        root,
        &[
            "add",
            ".node-version",
            "squeal.config.json",
            "bun.lock",
            "y.test.mjs",
        ],
    );
    git(root, &["commit", "-qm", "groups"]); // No required hold on the clean first Stop.
    let mut call = pair.native(0, Codex, "session-start", start(pair, "startup"), Capture);
    pair.launcher.wait(1, &mut call);
    pair.launcher.release();
    let out = call.finish();
    assert_eq!(
        (out.code, out.err, out.out.unwrap()),
        (0, String::new(), String::new())
    );
    let d = pair.connect(1, 0);
    pair.roots[0].snapshot(&d.server, "refresh");
    remaining(pair, 0);
    d
}

fn result(pair: &Pair<'_>, d: &Live, rev: i64, failures: i64) {
    let r = &pair.roots[0];
    let v = r.until(&d.server, |v| {
        v["observation"]["revision"] == rev
            && v["files"].as_array().unwrap().iter().any(|f| {
                f["path"] == "x.test.mjs"
                    && f["current"].as_bool() == Some(true)
                    && f["known"]["revision"] == rev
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
    assert!(y["key"].as_str().is_some() && y["phase"].is_null() && y["known"].is_null());
}

fn event(pair: &Pair<'_>, h: Harness, session: &str) -> Value {
    let cwd = pair.roots[0].name();
    if h == Antigravity {
        object! {"conversationId"=>session,"hookEventName"=>"Stop","cwd"=>cwd}
    } else {
        object! {"session_id"=>session,"hook_event_name"=>"Stop","cwd"=>cwd}
    }
}

#[track_caller]
fn stop(pair: &Pair<'_>, h: Harness, session: &str, reason: &str, policy: bool) {
    let out = pair
        .native(0, h, "stop", event(pair, h, session), Capture)
        .finish();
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
    assert_eq!(out.out.unwrap(), expected, "{session}");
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
        if outcome == Outcome::Fail && fingerprint.is_some() {
            assert_eq!(heard.fingerprint, fingerprint);
        }
        Ok(row.last_delivered_at)
    })
    .unwrap()
}

// D15: TS clips inside the second copy of w*8000 and loses FAIL and Not shown.
// 234 keeps the command once, then the whole diagnostic or an explicit count.
// If even Brief cannot fit, TS's preview loses the notice but retains why.
fn first(width: usize, h: Harness) -> String {
    let intro = "SQUEAL · registered at revision 1\nRevision 1 (changed helper.mjs).\nKnown failures: 1 (1 test);";
    let head = format!("{intro} {COUNTS}");
    if h == Codex {
        return head + X_CUT;
    }
    let name = "w".repeat(width);
    match width {
        8000=>format!("{head}
1 test file; 1 not run at revision 1 (not queued); `squeal run {name} --wait 60000` runs it now and waits for its result.

FAIL  [app] x.test.mjs > linked
      fixed diagnostic
      at x.test.mjs:26:33
      Recorded at an unknown time and load: the result that produced it is no longer identifiable in the store{WHY}"),
        9550=>format!("{intro} 1/2 test files current (run on the files as they are now).
1 manual test file not run at revision 1 (not queued). Run and wait: `squeal run {name} --wait 60000`.

Omitted failures: 1 (1 test).

See `squeal status`.{WHY}"),
        10000=>format!("{head}\n{}...{WHY}","w".repeat(9747)),
        _=>unreachable!(),
    }
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn oversized_first_failure() {
    for width in [8000, 9550, 10000] {
        fixture::with_clone(|pair| {
            let d = setup(pair, "manual", width);
            pair.roots[0].edit("broken", "first");
            result(pair, &d, 1, 1);
            for h in HOSTS {
                stop(pair, h, h.name(), &first(width, h), false);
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
