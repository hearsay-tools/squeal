//! 032-244: registered Stop on a Ready clone with only a linked engine.
use super::*;
use squeal_daemon::socket::native::Stamp;
use squeal_hooks::Event;
use std::time::{Duration, Instant};

fn active(pair: &Pair<'_>) -> Value {
    object! {
        "session_id"=>"session", "hook_event_name"=>"Stop", "cwd"=>pair.roots[0].name(),
        "stop_hook_active"=>true
    }
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn quiet_ends_without_paying() {
    regression(true, |pair, pin, failure| {
        let before = enter(pair, pin);
        check(pair, "stop", active(pair), "");
        ended(pair, pin, &before, false);
        told(pair, pin, Outcome::Pass);
        let prompt = input(pair, "UserPromptSubmit");
        let report = context("UserPromptSubmit", failure);
        check(pair, "user-prompt-submit", prompt.clone(), &report);
        assert_eq!(stamp(pair, pin).turn, 3);
        check(pair, "user-prompt-submit", prompt, "");
        assert_eq!(stamp(pair, pin).turn, 4);
        told(pair, pin, Outcome::Fail);
    });
}

fn ended(pair: &Pair<'_>, pin: &Pin, before: &Paid, handoff: bool) {
    let end = paid(pair, pin, 0);
    assert!(end.stamp == before.stamp && end.delivered.is_none());
    let idle = end.idle.unwrap();
    assert_eq!(idle.revision, Some(1));
    assert!(!idle.new_files && idle.handoff_at.is_some() == handoff);
    assert_eq!(idle.files, ["app\0x.test.mjs"]);
    let key: String = writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        tx.query_row(
            "SELECT key FROM test_file_keys WHERE worktree_id=? AND project='app' AND path='x.test.mjs'",
            [&pin.key().identity().worktree_id], |r| r.get(0),
        )
    }).unwrap();
    assert_eq!(
        idle.keys,
        Some(vec![("app\0x.test.mjs".into(), Some(key.into()))])
    );
}

fn enter(pair: &Pair<'_>, pin: &Pin) -> Paid {
    let read = object! {
        "session_id"=>"session", "hook_event_name"=>"PreToolUse", "cwd"=>pair.roots[0].name(),
        "tool_name"=>"Bash", "tool_input"=>object!{"command"=>"pwd"}
    };
    check(pair, "pre-tool-use", read, "");
    let state = paid(pair, pin, 0);
    assert_eq!(stamp(pair, pin).turn, 1);
    assert!(state.idle.is_none() && state.delivered.is_none());
    told(pair, pin, Outcome::Pass);
    state
}

fn stamp(pair: &Pair<'_>, pin: &Pin) -> Stamp {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        let stamp = consumers::preflight(tx, pin.key(), Some(pin), Codex)?.unwrap();
        assert!(&stamp.generation == pin.generation());
        Ok(stamp)
    })
    .unwrap()
}

// 130's until-start marker belongs to this worktree only, not the live peer.
fn stopped(pair: &Pair<'_>, pin: &Pin, run: impl FnOnce()) {
    use squeal_keys::digest::sha256_hex;
    use std::{io::Write, os::unix::fs::MetadataExt};
    const MARK: &str = r#"{"at":1,"untilStart":true,"tree":null}"#;
    let digest = sha256_hex(&[
        pair.scratch.clone_id().as_bytes(),
        b"\0",
        pin.key().identity().worktree_id.as_bytes(),
    ]);
    let socket = pair.scratch.socket().unwrap();
    let mut file = tempfile::Builder::new()
        .prefix(&format!("stop-{digest}.json"))
        .rand_bytes(0)
        .tempfile_in(socket.parent().unwrap())
        .unwrap();
    file.write_all(MARK.as_bytes()).unwrap();
    run();
    file.as_file().try_lock().unwrap();
    assert_eq!(
        file.as_file().metadata().unwrap().ino(),
        fs::symlink_metadata(file.path()).unwrap().ino()
    );
    assert_eq!(fs::read_to_string(file.path()).unwrap(), MARK);
    file.close().unwrap();
}

// TS 0.1.811 shared/stop.ts can describe retained validity as current. As
// in 232, require the recorded match only. Unlike 232 the latest closure
// belongs to a different key on the peer: no helper import attribution.
fn news(presence: &str) -> String {
    format!("SQUEAL · 1 check changed (1 test) at revision 1
Revision 1 (changed helper.mjs): {presence} No dependencies are installed in this worktree; failures that cannot find a package are expected until an install.

FAIL  [app] x.test.mjs > linked
      PASS -> FAIL, seen by Squeal's run at revision 1, stale
      fixed diagnostic
      at x.test.mjs:26:33

Full output: squeal why '[app] x.test.mjs > linked'
Recorded at revision 1; workspace not verified.
Recorded failures: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 1).
Checks (excluding setup): 2 matched, 0 pending, 0 stale, 0 unknown. File-level subset: 1 matched, 0 pending, 0 stale, 0 unknown. Listed test files: 1 matched, 0 pending, 0 stale, 0 unknown. `squeal status` shows details.")
}

const STOPPED: &str = "The daemon is stopped until `squeal start` (`squeal stop --until-start`); no edit or Git operation starts one; results are as of revision 1.";

fn block(reason: &str) -> String {
    to_string(&object! {"decision"=>"block", "reason"=>reason})
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn stopped_rejects_lost_output_then_pays_once() {
    regression(true, |pair, pin, _| {
        let before = enter(pair, pin);
        stopped(pair, pin, || {
            let stop = input(pair, "Stop");
            let event = Event::Stop {
                active: false,
                guarded: false,
            };
            votes::reject(pair, pin, event, &news(STOPPED));
            lost_live(pair, 0, Codex, "stop", stop.clone());
            let lost = paid(pair, pin, 0);
            assert!(lost.stamp == before.stamp && lost.idle.is_none());
            assert_eq!((lost.seen, lost.delivered), (before.seen, None));
            told(pair, pin, Outcome::Pass);
            check(pair, "stop", stop.clone(), &block(&news(STOPPED)));
            let heard = paid(pair, pin, 1);
            assert!(heard.stamp == before.stamp && heard.idle.is_none());
            assert_eq!(heard.delivered, Some(heard.seen));
            told(pair, pin, Outcome::Fail);
            check(pair, "stop", stop, "");
            let end = paid(pair, pin, 1);
            assert!(end.stamp == before.stamp && end.delivered == heard.delivered);
            let idle = end.idle.unwrap();
            assert!(idle.files.is_empty() && idle.handoff_at.is_none());
            assert_eq!(idle.revision, Some(1));
        });
    });
}

fn register(pair: &mut Pair<'_>, prefix: &str) -> (Live, Pin) {
    let path = pair.roots[0].path.join("squeal.config.json");
    let config = fs::read_to_string(&path).unwrap();
    fs::write(path, config.replacen('{', prefix, 1)).unwrap();
    let d = empty_start(pair);
    let header = context("SessionStart", HEADER);
    check(pair, "session-start", start(pair, "resume"), &header);
    (d, resolve(pair, "main"))
}

fn resolve(pair: &Pair<'_>, agent: &str) -> Pin {
    writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
        pair.key(0, "session", agent).resolve(tx)
    })
    .unwrap()
    .unwrap()
}

#[test]
#[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
fn child_leave_survives_loss_until_policy_block_then_departs() {
    fixture::with_clone(|pair| {
        let (d, main) = register(pair, r#"{"stop":{"blockOnKnownFailures":true},"#);
        let child = |name: &str, active: bool| {
            object! {
                "session_id"=>"session", "hook_event_name"=>name, "agent_id"=>"child",
                "cwd"=>pair.roots[0].name(), "stop_hook_active"=>active
            }
        };
        let start = child("SubagentStart", false);
        let stop = child("SubagentStop", false);
        let last = child("SubagentStop", true);
        let out = pair
            .native(0, Codex, "subagent-start", start, Capture)
            .finish();
        assert_eq!((out.code, out.err), (0, String::new()));
        assert_eq!(
            squeal_json::parse(&out.out.unwrap()).unwrap()["hookSpecificOutput"]["hookEventName"],
            "SubagentStart"
        );
        let pin = resolve(pair, "child");
        assert!(pin.generation() != main.generation());
        pair.roots[0].edit("broken", "before-loss");
        pair.produced(&d, 0, 1, 1);
        without_engine(pair, d, true, |pair| {
            stopped(pair, &pin, || {
                pair.roots[0].edit("good", "unobserved");
                let parent = paid(pair, &main, 0);
                let before = paid(pair, &pin, 0);
                let leaving = || {
                    writer::snapshot(pair.scratch, StoreKind::Main, |tx| pin.leave_stamp(tx))
                        .unwrap()
                };
                assert!(leaving().is_none() && before.idle.is_some());
                assert_eq!(stamp(pair, &pin).turn, 0);
                lost_live(pair, 0, Codex, "subagent-stop", stop.clone());
                let lost = paid(pair, &pin, 0);
                assert!(
                    leaving().is_some() && lost.stamp == before.stamp && lost.idle == before.idle
                );
                assert_eq!((lost.seen, lost.delivered), (before.seen, None));
                told(pair, &pin, Outcome::Pass);
                let reason = format!(
                    "Squeal policy stop.blockOnKnownFailures is on. Against the recorded keys at revision 1: 1 failure (matched): [app] x.test.mjs > linked (failed at revision 1).\n\n{}",
                    news(STOPPED)
                );
                check(pair, "subagent-stop", stop, &block(&reason));
                let heard = paid(pair, &pin, 1);
                assert!(leaving().is_none() && heard.idle.is_none());
                assert_eq!(stamp(pair, &pin).turn, 1);
                assert_eq!(heard.delivered, Some(heard.seen));
                told(pair, &pin, Outcome::Fail);
                check(pair, "subagent-stop", last, "");
                writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
                    assert!(
                        pin.key().resolve(tx)?.is_none() && pin.key().registration(tx)?.is_none()
                    );
                    Ok(())
                })
                .unwrap();
                let after = paid(pair, &main, 0);
                assert!(after.stamp == parent.stamp && after.idle == parent.idle);
                assert_eq!((after.seen, after.delivered), (parent.seen, None));
                told(pair, &main, Outcome::Pass);
            })
        });
    });
}

mod slow {
    use super::*;

    #[derive(PartialEq)]
    struct Slow {
        turn: consumers::Turn,
        recorded: bool,
        delivered: Option<i64>,
    }

    fn slow_state(pair: &Pair<'_>, pin: &Pin) -> Slow {
        writer::snapshot(pair.scratch, StoreKind::Main, |tx| {
            let row = consumers::candidates(tx, &pin.key().identity().worktree_id)?
                .into_iter()
                .find(|r| r.pin == *pin)
                .unwrap();
            Ok(Slow {
                turn: pin.turn(tx)?,
                recorded: pin.read(tx, Slot::StopWait)?.waits(Codex),
                delivered: row.last_delivered_at,
            })
        })
        .unwrap()
    }

    // TS shared/stop-slow.ts charges the hold before output. Exercise a saved
    // End and a Slow still parked when stdout disappears.
    #[derive(PartialEq)]
    enum Schedule {
        FastFirst,
        Disconnect,
        Reject,
    }

    fn handoff(pair: &Pair<'_>, pin: &Pin, schedule: &Schedule) {
        let before = paid(pair, pin, 0);
        assert!(before.idle.is_none() && before.delivered.is_none());
        let fast = || check(pair, "stop", active(pair), "");
        if *schedule == Schedule::Disconnect {
            let mut call = pair.native(0, Codex, "stop-slow", active(pair), Disconnect);
            let by = Instant::now() + Duration::from_secs(3);
            while !slow_state(pair, pin).recorded {
                call.assert_running();
                assert!(Instant::now() < by, "missing RecordWait");
                std::thread::sleep(Duration::from_millis(5));
            }
            assert!(
                writer::snapshot(pair.scratch, StoreKind::Main, |tx| before.stamp.current(tx))
                    .unwrap()
            );
            assert!(slow_state(pair, pin).turn.idle.is_none());
            call.disconnect();
            fast();
            let out = call.finish();
            assert_eq!((out.code, out.err, out.out), (0, String::new(), None));
            return;
        }
        fast();
        ended(pair, pin, &before, true);
        told(pair, pin, Outcome::Pass);
        let news = news("No daemon is running; results are as of revision 1.");
        let reason = format!("Squeal policy checks puts the suite group at stop. Recorded for the suite group at revision 1: 1 matched failure: [app] x.test.mjs > linked (failed at revision 1).
This is Stop's last hold this turn: no later Stop in it waits for the suite group, and `squeal run suite --wait` runs it and waits for its results.\n\n{news}
suite: 1 test file listed; 0 pending. Scheduled when the agent pauses, and Stop waits up to 2 min; `squeal run suite --wait 60000` waits for results.");
        if *schedule == Schedule::Reject {
            votes::reject(pair, pin, Event::StopSlow { guarded: false }, &reason);
        } else {
            check(pair, "stop-slow", active(pair), &block(&reason));
        }
    }

    fn required(schedule: Schedule) {
        fixture::with_clone(|pair| {
            let policy = r#"{"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}],"#;
            let (d, pin) = register(pair, policy);
            let prompt = input(pair, "UserPromptSubmit");
            check(pair, "user-prompt-submit", prompt.clone(), "");
            pair.roots[0].edit("broken", "required");
            pair.produced(&d, 0, 1, 1);
            without_engine(pair, d, true, |pair| {
                pair.roots[0].edit("good", "unobserved");
                let turn = stamp(pair, &pin).turn;
                handoff(pair, &pin, &schedule);
                let lost = schedule != Schedule::FastFirst;
                let after = slow_state(pair, &pin);
                assert_eq!(stamp(pair, &pin).turn, turn + 1);
                assert!(after.turn.idle.is_none() && after.recorded);
                assert_eq!((after.turn.holds, after.delivered.is_none()), (1, lost));
                told(pair, &pin, if lost { Outcome::Pass } else { Outcome::Fail });
                check(pair, "stop-slow", active(pair), "");
                assert!(slow_state(pair, &pin) == after);
                assert_eq!(stamp(pair, &pin).turn, turn + 1);
                if lost {
                    let tier = "suite: 1 test file; 1 not run at revision 1. Squeal has not queued them, and Stop waits up to 2 min for them; `squeal run suite --wait 60000` runs it now and waits for its result.";
                    let text = failure(true).replace("\n\nFAIL", &format!("\n{tier}\n\nFAIL"));
                    let report = context("UserPromptSubmit", &text);
                    check(pair, "user-prompt-submit", prompt.clone(), &report);
                    told(pair, &pin, Outcome::Fail);
                }
                check(pair, "user-prompt-submit", prompt, "");
                assert_eq!(slow_state(pair, &pin).turn.holds, 0);
            });
        });
    }

    #[test]
    #[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
    fn takes_the_handoff() {
        required(Schedule::FastFirst);
    }

    #[test]
    #[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
    fn loses_output_not_the_hold() {
        required(Schedule::Disconnect);
    }

    #[test]
    #[ignore = "needs matching SQUEAL_BIN, both explicit Node pins and Linux subreaper"]
    fn vote_requires_the_original_history() {
        required(Schedule::Reject);
    }
}

// The CLI keeps the epoch private. Use separate tag 12 admissions with the
// exact shell settings. Only the original route can retire the real report.
mod votes {
    use super::*;
    use squeal_daemon::socket::{
        self, Refusal, Request, Settings,
        native::{Operation, Prior, Reply, Route},
    };
    use squeal_hooks::{Action, Answer, Hook, Prepare, Process, Reply as H};

    fn settings(pair: &Pair<'_>) -> Settings {
        let path = pair.roots[0].path.with_file_name("settings-0");
        let facts = squeal_json::parse(&fs::read_to_string(path).unwrap()).unwrap();
        let root = &facts["roots"].as_array().unwrap()[0];
        Settings {
            root: root["root"].as_str().unwrap().into(),
            home: root["home"].as_str().unwrap().into(),
            git: root["git"].as_str().unwrap().into(),
            node: root["node"].as_str().unwrap().into(),
            bundle: root["bundle"].as_str().unwrap().into(),
            env: root["env"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.as_str().unwrap().into(), v.as_str().unwrap().into()))
                .collect(),
        }
    }

    pub(super) fn reject(pair: &Pair<'_>, pin: &Pin, event: Event, expected: &str) {
        use std::time::{SystemTime, UNIX_EPOCH};
        let settings = settings(pair);
        let by = Instant::now() + Duration::from_secs(2);
        let server = socket::ping(pair.scratch, by).unwrap();
        let send = |op: Operation, action| {
            let hook = Hook {
                harness: Codex,
                session: "session".into(),
                agent: "main".into(),
                action,
            };
            let req = Request::Native {
                settings: settings.clone(),
                op: op.clone(),
                hook: hook.clone(),
            };
            let value = socket::call(pair.scratch, &server, &req, by).unwrap()?;
            Reply::decode(&op, &hook, &value)
        };
        let op = Operation::Admit {
            engine: None,
            prior: Prior::Expected(stamp(pair, pin)),
        };
        let action = Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_millis() as i64,
            process: Some(Process::Pid(std::process::id())),
            command: "squeal".into(),
            skill: None,
            event,
        }));
        let Reply::Hook {
            route: Route::History(epoch),
            reply:
                H::Answer {
                    generation: Some(g),
                    report: Some(report),
                    answer: Answer::Block(text),
                },
        } = send(op, action).unwrap()
        else {
            panic!("expected a held peer block")
        };
        assert!(&g == pin.generation());
        assert_eq!(text, expected);
        let vote = |epoch: String, accepted| {
            send(
                Operation::Control { epoch },
                Action::Verdict {
                    report: report.clone(),
                    accepted,
                },
            )
        };
        let mut wrong = epoch.clone();
        wrong.replace_range(1..2, if &epoch[1..2] == "0" { "1" } else { "0" });
        assert_eq!(vote(wrong, true).err(), Some(Refusal::Conflict));
        let retired = vote(epoch.clone(), false).unwrap();
        let ack = H::Verdict {
            report: report.clone(),
            accepted: false,
        };
        assert!(
            retired
                == Reply::Hook {
                    route: Route::History(epoch.clone()),
                    reply: ack
                }
        );
        assert_eq!(vote(epoch, true).err(), Some(Refusal::Conflict));
        told(pair, pin, Outcome::Pass);
    }
}
