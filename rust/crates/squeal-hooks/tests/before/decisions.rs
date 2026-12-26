use super::*;
use squeal_hooks::{Event, Harness};
use squeal_json::JsString;
use squeal_text::{check::CheckId, detail::checks::Validity, work::focused_views::SourceLocation};

// 88 produces this PASS -> FAIL-only peek, never first-observed, changed-failure or recovery.
const DELTA: &str = "SQUEAL · 1 check changed (1 test) at revision 2\nRevision 2 (changed src/math.ts).\n\nFAIL  src/math.test.ts > math > adds\n      PASS -> FAIL, seen by Squeal's run at revision 1\n      expected 3 to be 4\n      at src/a.ts:3:5\n\nFull output: squeal why 'src/math.test.ts > math > adds'";
fn event(tool: &str, command: &str) -> Event {
    Event::Before {
        tool: tool.into(),
        command: Some(command.into()),
        cwd: "/alias".into(),
        stays: false,
    }
}
fn file(path: &str) -> TestFileRef {
    TestFileRef {
        project: "".into(),
        path: path.into(),
    }
}
fn check(path: &str) -> CheckId {
    CheckId::Test {
        project: "".into(),
        test_path: path.into(),
        full_name: "math > adds".into(),
    }
}
fn proof<'a>(engine: &'a [Observed<'a>], states: &'a [State<'a>]) -> FileEvidence<'a> {
    FileEvidence {
        key: Some("k"),
        engine_key: Some("k"),
        pending: false,
        engine,
        states,
    }
}
fn snapshot<'a>(
    ctx: &'a Context<'a>,
    input: &'a JsString,
    files: &'a [TestFileRef],
    evidence: &'a [FileEvidence<'a>],
) -> Live<'a> {
    Live {
        revision: 1,
        alive: true,
        fresh: true,
        listed: true,
        complete: true,
        refined: true,
        installed: true,
        deny_when_current: true,
        resolved: Resolved {
            input,
            context: ctx,
        },
        listing: Listing {
            files,
            configured: &[],
            omitted: Some(0),
            vitest_excludes: false,
            filters_from: HERE,
            matching: &Ordinary,
        },
        evidence,
    }
}

#[test]
fn lost_denial_and_continuation() {
    let mut count = 0;
    for row in GOLDEN
        .lines()
        .map(|line| parse(line).unwrap())
        .filter(|r| !r["harness"].is_null())
    {
        count += 1;
        let harness = match row["harness"].as_str().unwrap() {
            "claude" => Harness::ClaudeCode,
            "codex" => Harness::Codex,
            "pi" => Harness::Pi,
            "ag" => Harness::Antigravity,
            "oc" => Harness::OpenCode,
            _ => panic!(),
        };
        let scenario = row["scenario"].as_str().unwrap();
        let call = event(row["toolName"].as_str().unwrap(), "npx vitest run");
        let ctx = context("/repo");
        let path = "src/math.test.ts";
        let files = [file(path), file("new.ts")];
        let id = check(path);
        let engine = [Observed {
            check: &id,
            outcome: if scenario == "fail" {
                Outcome::Fail
            } else {
                Outcome::Pass
            },
        }];
        let summary = "expected 3 to be 4".into();
        let location = SourceLocation {
            path: "src/a.ts".into(),
            line: 3.,
            column: 5.,
        };
        let states = [State {
            result: engine[0],
            validity: Validity::Current,
            summary: Some(&summary),
            location: Some(&location),
            inherited: None,
        }];
        let mut proofs = [proof(&engine, &states), proof(&[], &[])];
        proofs[0].pending = scenario == "pending";
        let n = if scenario == "missing" { 2 } else { 1 };
        let input = "/alias".into();
        let mut live = snapshot(&ctx, &input, &files[..n], &proofs[..n]);
        live.alive = scenario != "dead";
        live.refined = scenario != "unrefined";
        live.listing.omitted = match scenario {
            "omit" => Some(1),
            "unlisted-count" => None,
            _ => Some(0),
        };
        live.listing.vitest_excludes = scenario == "exclude";
        let policy = Policy {
            on_regression: scenario != "off",
            deny_when_current: scenario != "off",
        };
        let mut consumer = if scenario == "absent" {
            Consumer::Unregistered
        } else {
            Consumer::Available
        };
        let mut regression =
            scenario == "regress" || (scenario == "off" && row["toolName"] == "Write");
        let delta = DELTA.into();
        let mut turn = "idle";
        for (i, accept) in [false, true, true].into_iter().enumerate() {
            let request = plan(harness, &call, policy, Some(live.resolved));
            let peek = if regression {
                Peek::PassToFail(&delta)
            } else {
                Peek::Silent
            };
            let decision = request.decide(consumer, peek, Some(&live));
            let held = matches!(decision, Decision::HoldPeek { .. });
            let reason = match decision {
                Decision::Allow(effect) => {
                    if effect != Immediate::None {
                        turn = "in-turn";
                    }
                    Value::Null
                }
                Decision::Spend {
                    reason,
                    resume,
                    revision,
                    selected,
                } => {
                    assert_eq!((revision, selected), (1, vec![0]));
                    consumer = Consumer::Spent;
                    if resume {
                        turn = "in-turn";
                    }
                    reason.into()
                }
                Decision::HoldPeek { reason } => {
                    if accept {
                        turn = "in-turn";
                        regression = false;
                    }
                    reason.into()
                }
            };
            assert_eq!(
                object! {"reason"=>reason,"held"=>held,"spent"=>consumer==Consumer::Spent,"turn"=>turn},
                row["outcomes"][i],
                "control {count}/{i}"
            );
        }
    }
    assert_eq!(count, 38);
}

#[path = "proof.rs"]
mod proofs;

#[test]
fn reasons_include_exact_failures_inheritance_and_directory_counts() {
    let row = GOLDEN
        .lines()
        .map(|line| parse(line).unwrap())
        .find(|r| !r["reason"].is_null())
        .unwrap();
    let files: Vec<_> = row["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| TestFileRef::decode(f, "file").unwrap())
        .collect();
    let rows = row["states"].as_array().unwrap();
    let ids: Vec<_> = rows
        .iter()
        .map(|s| CheckId::decode(&s["check"], "id").unwrap())
        .collect();
    let locations: Vec<_> = rows
        .iter()
        .map(|s| {
            (!s["location"].is_null())
                .then(|| SourceLocation::decode(&s["location"], "loc").unwrap())
        })
        .collect();
    let root = "/other".into();
    let states: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let origin = &s["origin"];
            let worktree_id = origin["worktreeId"].as_js_str().unwrap();
            let result = Observed {
                check: &ids[i],
                outcome: match s["outcome"].as_str().unwrap() {
                    "pass" => Outcome::Pass,
                    "fail" => Outcome::Fail,
                    "skip" => Outcome::Skip,
                    _ => panic!(),
                },
            };
            State {
                result,
                validity: Validity::decode(&s["validity"], "validity").unwrap(),
                summary: s["summary"].as_js_str(),
                location: locations[i].as_ref(),
                inherited: Some(Inherited {
                    worktree_id,
                    root: (worktree_id == "other").then_some(&root),
                    commit: origin["commit"].as_js_str(),
                }),
            }
        })
        .collect();
    let proofs: Vec<_> = states
        .iter()
        .map(|s| proof(std::slice::from_ref(&s.result), std::slice::from_ref(s)))
        .collect();
    let ctx = context("/repo");
    let alias = "/alias".into();
    let mut live = snapshot(&ctx, &alias, &files, &proofs);
    live.revision = 17;
    let call = event("Bash", "vitest run");
    let plan = plan(
        Harness::Codex,
        &call,
        Policy {
            on_regression: true,
            deny_when_current: true,
        },
        Some(live.resolved),
    );
    let Decision::Spend { reason, .. } =
        plan.decide(Consumer::Available, Peek::Unavailable, Some(&live))
    else {
        panic!()
    };
    assert_eq!(Value::from(reason), row["reason"]);
}
