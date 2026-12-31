use super::*;

fn fixture(wait_ms: u32, test: &str) -> Fixture {
    let mut f = Fixture::new();
    let s = &mut f.settings;
    s.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    s.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    s.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&s.node, None).unwrap(),
    );
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    let config = format!(
        r#"{{
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}},"lint":{{"enabled":false}},"complexity":{{"enabled":false}},
        "stop":{{"slowWaitMs":{wait_ms}}},"checks":[{{"name":"suite","runner":"nodeTest","at":"stop"}}]
    }}"#
    );
    fs::write(s.root.join("squeal.config.json"), config).unwrap();
    fs::create_dir(s.root.join("node_modules")).unwrap();
    fs::write(s.root.join("x.test.mjs"), test).unwrap();
    f
}

pub(super) fn live(harness: Harness, wait_ms: u32, test: &str) -> Case {
    let case = Case::new(fixture(wait_ms, test), harness);
    case.event(|ctx| {
        let proof = ctx.engine().unwrap().evidence(end()).unwrap();
        assert!(proof.files[0].required && !proof.files[0].current);
    });
    case
}

pub(super) const RED: &str =
    "import test from 'node:test'; test('owed',()=>{throw Error('wrong')});";

#[test]
#[ignore = "requires paired Node executables"]
fn stamped_open_takes_turn_before_antigravity_continue_without_a_run() {
    let c = live(Harness::Antigravity, 0, RED);
    c.handoff(hooks::now().unwrap());
    let Reply::Answer {
        answer: Answer::Continue(text),
        report,
        ..
    } = c.start()
    else {
        panic!("expected continue")
    };
    let text = text.as_str().unwrap();
    assert!(
        text.contains("after 0 s 1 suite test file is still not current at revision"),
        "{text}"
    );
    assert!(text.contains("x.test.mjs. `sq run suite --wait` waits for their results."));
    assert!(text.contains("This is Stop's last hold this turn:"));
    assert!(text.contains("\n\nSQUEAL"), "{text}");
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    if let Some(report) = report {
        c.vote(report, false);
    }
    silent(c.start());
    c.event(|ctx| assert_eq!(ctx.engine().unwrap().last().unwrap().notifications, 0));
}

fn held(reply: Reply) -> ReportId {
    let Reply::Answer {
        report: Some(report),
        answer: Answer::Block(text),
        ..
    } = reply
    else {
        panic!("expected held failure news")
    };
    let text = text.as_str().unwrap();
    assert!(text.contains("`sq run suite --wait`"));
    let (reason, news) = text.split_once("\n\nSQUEAL").expect("reason before news");
    assert!(reason.contains("1 check fails: ") && reason.contains("owed"));
    assert!(news.contains("FAIL") && news.contains("sq why"), "{text}");
    report
}

fn another_stop(c: &Case) -> Reply {
    c.write(Write::Prompt);
    c.handoff(hooks::now().unwrap());
    c.start()
}

/// Goes on until the Stop has asked for its groups. When the engine moves
/// during a read, the Stop wants to be polled again at once, as clients do. On
/// macOS that also comes some moments after an edit.
#[track_caller]
fn asked(c: &Case, begin: impl FnOnce() -> Reply) -> WaitId {
    let requests = || crate::service::hooks::drive::Step::slow_calls().1;
    let (before, by) = (requests(), Instant::now() + Duration::from_secs(5));
    let mut token = pending(begin());
    while requests() == before {
        assert!(Instant::now() < by, "the Stop did not ask for its groups");
        thread::sleep(Duration::from_millis(1));
        token = pending(c.send(Action::Poll(token)).unwrap());
    }
    token
}

/// Polls as clients do until the Stop has its answer. An edited file also runs
/// without the Stop, so the answer can come before it asks for a group.
#[track_caller]
fn answered(c: &Case, begin: impl FnOnce() -> Reply) -> Reply {
    let by = Instant::now() + Duration::from_secs(8);
    let mut reply = begin();
    while let Reply::Pending { wait, retry_ms, .. } = reply {
        assert!(Instant::now() < by, "the Stop has no answer");
        thread::sleep(Duration::from_millis(retry_ms.min(25).into()));
        reply = c.send(Action::Poll(wait)).unwrap();
    }
    reply
}

fn finished(c: &Case, wait_id: WaitId) -> Reply {
    c.event(|ctx| {
        wait(|| {
            ctx.engine()
                .unwrap()
                .last()
                .is_ok_and(|o| !o.running && !o.pending && o.notifications > 0)
        })
    });
    c.send(Action::Poll(wait_id)).unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn group_run_rejected_then_accepted_failure_and_recovery() {
    let c = live(Harness::ClaudeCode, 10000, RED);
    let before = pending(c.start());
    c.handoff(hooks::now().unwrap());
    let lost = held(answered(&c, || c.send(Action::Poll(before)).unwrap()));
    let (turn, _, epoch) = c.state();
    assert!(turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    c.vote(lost, false);
    let (turn, _, after) = c.state();
    assert!(turn.idle.is_none());
    assert_eq!((turn.holds, after), (1, epoch));
    silent(c.start());
    let accepted = held(another_stop(&c));
    c.vote(accepted, true);
    silent(another_stop(&c));
    silent(another_stop(&c));
    c.event(|ctx| assert_eq!(ctx.engine().unwrap().last().unwrap().notifications, 1));

    // Same test, new fingerprint. Accept it only after recovery at a newer key.
    let change = |source: &str| {
        fs::write(c.f.settings.root.join("x.test.mjs"), source).unwrap();
        c.event(|ctx| {
            ctx.engine().unwrap().evidence(end()).unwrap();
        });
    };
    change(&RED.replace("wrong", "changed"));
    let changed = held(answered(&c, || another_stop(&c)));
    c.event(|ctx| assert!(ctx.engine().unwrap().last().unwrap().notifications >= 2));
    change("import test from 'node:test'; test('owed',()=>{});");
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        let queued = crate::late::beside_edit(|| h.request_groups(&["suite"], end()));
        assert_eq!(queued, 1);
        wait(|| {
            ctx.engine()
                .unwrap()
                .last()
                .is_ok_and(|o| o.notifications >= 3)
        });
    });
    c.vote(changed, true);
    silent(another_stop(&c));
    silent(another_stop(&c));
    evidence::recovery(&c);
}

const GATE: &str = r#"import test from 'node:test';
import {existsSync,appendFileSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {setTimeout} from 'node:timers/promises';
test('owed', async()=>{
 const dir=tmpdir();appendFileSync(dir+'/starts','x');
 const end=Date.now()+10000;
 while(!existsSync(dir+'/go')){if(Date.now()>end)throw Error('test gate');await setTimeout(10)}
 throw Error('wrong');
});"#;

#[test]
#[ignore = "requires paired Node executables"]
fn running_required_file_uses_one_budget_and_one_request() {
    let c = std::rc::Rc::new(live(Harness::Codex, 1500, GATE));
    let stamp = hooks::now().unwrap();
    movement::with_owed_file(&c, stamp);
    let running = asked(&c, || c.start());
    c.event(|ctx| wait(|| ctx.engine().unwrap().temp().join("starts").exists()));
    let next = pending(c.send(Action::Poll(running)).unwrap());
    thread::sleep(Duration::from_millis(1500));
    // At timeout the first fallback loses its read. The next poll must
    // still time out, not start another budget or submit the group again.
    movement::move_idle(&c, stamp);
    let retry = pending(c.send(Action::Poll(next)).unwrap());
    let result = c.send(Action::Poll(retry));
    c.event(|ctx| {
        assert_eq!(
            fs::read(ctx.engine().unwrap().temp().join("starts")).unwrap(),
            b"x"
        );
        fs::write(ctx.engine().unwrap().temp().join("go"), "").unwrap();
    });
    let Reply::Answer {
        answer: Answer::Block(text),
        report: None,
        ..
    } = result.unwrap()
    else {
        panic!("expected timeout at original deadline")
    };
    let text = text.as_str().unwrap();
    assert!(
        text.contains("after 1.5 s 1 suite test file is still not current at revision"),
        "{text}"
    );
    assert!(text.contains("x.test.mjs. `sq run suite --wait`"));
    assert_eq!(c.state().0.holds, 1);
}

#[test]
#[ignore = "requires paired Node executables"]
fn rejected_wake_leaves_one_slow_winner_and_no_rebinding() {
    let c = live(Harness::Codex, 0, RED);
    let first = pending(c.start());
    assert!(matches!(c.send(c.hook().action), Err(Refusal::Busy)));
    let epoch = c.state().2;
    c.handoff(hooks::now().unwrap());
    wake(&c, false);
    assert_eq!(c.state().2, epoch);
    assert!(matches!(
        c.send(Action::Poll(first.clone())),
        Ok(Reply::Answer {
            answer: Answer::Block(_),
            ..
        })
    ));
    assert!(matches!(
        c.send(Action::Poll(first)),
        Err(Refusal::Conflict)
    ));
    let (turn, _, next) = c.state();
    assert!(next > epoch && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
}

fn long_stop(c: &Case) -> Reply {
    c.handoff(hooks::now().unwrap());
    let Action::Prepare(mut p) = c.hook().action else {
        unreachable!()
    };
    p.command = "x".repeat(8001).into();
    c.send(Action::Prepare(p)).unwrap()
}

#[test]
#[ignore = "requires paired Node executables"]
fn oversized_status_takes_the_handoff_before_output() {
    let c = live(Harness::Codex, 0, RED);
    let Reply::Answer {
        answer: Answer::Block(text),
        report: None,
        ..
    } = long_stop(&c)
    else {
        panic!("expected a decided status")
    };
    assert!(text.len_utf16() > 10_000 && text.as_str().unwrap().contains("\n\nSQUEAL · status"));
    let (turn, recorded, _) = c.state();
    assert!(recorded && turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    silent(c.start());
}

#[test]
#[ignore = "requires paired Node executables"]
fn oversized_continue_keeps_the_hold_when_news_is_lost() {
    let c = live(Harness::Antigravity, 0, RED);
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        h.request_groups(&["suite"], end()).unwrap();
        wait(|| h.last().is_ok_and(|o| o.notifications > 0 && !o.running));
    });
    let Reply::Answer {
        answer: Answer::Continue(text),
        report: Some(id),
        ..
    } = long_stop(&c)
    else {
        panic!("expected held failure news")
    };
    assert!(text.len_utf16() > 10_000 && text.as_str().unwrap().contains(" why "));
    assert_eq!(c.state().0.holds, 1);
    c.vote(id, false);
    let (turn, _, _) = c.state();
    assert!(turn.idle.is_none());
    assert_eq!(turn.holds, 1);
    silent(c.start());
    let Reply::Answer {
        answer: Answer::Continue(_),
        report: Some(next),
        ..
    } = another_stop(&c)
    else {
        panic!("the lost delta is still owed")
    };
    c.vote(next, true);
    silent(another_stop(&c));
}

#[test]
#[ignore = "requires paired Node executables"]
fn over_wire_status_projects_before_takeover_or_refuses_without_spending() {
    for harness in [Harness::Codex, Harness::Antigravity, Harness::ClaudeCode] {
        let f = fixture(0, RED);
        let config = f.settings.root.join("squeal.config.json");
        let policy = fs::read_to_string(&config)
            .unwrap()
            .replace("suite", &"w".repeat(155_000));
        fs::write(config, policy).unwrap();
        let c = Case::new(f, harness);
        c.event(|ctx| {
            ctx.engine().unwrap().evidence(end()).unwrap();
        });
        c.handoff(hooks::now().unwrap());
        if harness != Harness::ClaudeCode {
            let Reply::Answer {
                answer,
                report: None,
                ..
            } = c.start()
            else {
                panic!("missing projected hold")
            };
            match (harness, answer) {
                (Harness::Codex, Answer::Block(text)) => assert_eq!(text.len_utf16(), 8000),
                (Harness::Antigravity, Answer::Continue(text)) => {
                    assert_eq!(text.len_utf16(), 10000)
                }
                _ => panic!("wrong host decision"),
            }
            let (turn, recorded, _) = c.state();
            assert!(recorded && turn.idle.is_none());
            assert_eq!(turn.holds, 1);
            continue;
        }
        assert_eq!(c.send(c.hook().action).err(), Some(Refusal::TooLarge));
        let (turn, recorded, _) = c.state();
        assert!(recorded && turn.idle.is_some());
        assert_eq!(turn.holds, 0);
    }
}

#[path = "evidence.rs"]
mod evidence;

#[path = "direct_live.rs"]
mod direct_live;
#[path = "handoff.rs"]
mod handoff;
#[path = "history.rs"]
mod history;
#[path = "movement.rs"]
mod movement;

#[test]
#[ignore = "requires paired Node executables"]
fn unchanged_refresh_fresh_and_checkpoint_skip_closures() {
    let f = fixture(1000, "import {it} from 'vitest'; it('x',()=>{});");
    let root = &f.settings.root;
    let calls = root.parent().unwrap().join("calls");
    fs::write(root.join("package.json"), "{}").unwrap();
    fs::write(root.join(".gitignore"), "node_modules/\n").unwrap();
    std::os::unix::fs::symlink(
        concat!(env!("CARGO_MANIFEST_DIR"), "/../../../node_modules/vitest"),
        root.join("node_modules/vitest"),
    )
    .unwrap();
    fs::write(
        root.join("squeal.config.json"),
        r#"{"coverage":{"enabled":false},"lint":{"enabled":false}}"#,
    )
    .unwrap();
    fs::write(
        root.join("vitest.config.mjs"),
        r#"
import {appendFileSync} from 'node:fs';
import {createInterface} from 'node:readline';
createInterface({input:process.stdin}).on('line', line => {
  if (JSON.parse(line.slice(20)).m === 'closure') appendFileSync('../calls','x');
});
export default {test:{cache:false,include:['*.test.mjs']}};
"#,
    )
    .unwrap();
    let c = Case::new(f, Harness::Codex);
    c.event(|ctx| {
        let h = ctx.engine().unwrap();
        h.refresh(false, end()).unwrap();
        let before = fs::read(&calls).unwrap();
        assert!(!before.is_empty());
        h.fresh(end()).unwrap();
        h.refresh(false, end()).unwrap();
        let query = crate::socket::Checkpoint {
            files: ["missing".into()].into(),
            wait: true,
            refresh: true,
            selection: false,
            analysis: false,
            queue: false,
            rest: None,
        };
        h.checkpoint(query, end()).unwrap();
        assert_eq!(fs::read(&calls).unwrap(), before);
        fs::write(
            c.f.settings.root.join("x.test.mjs"),
            "import {it} from 'vitest'; it('edited',()=>{});",
        )
        .unwrap();
        h.refresh(false, end()).unwrap();
        assert!(fs::read(&calls).unwrap().len() > before.len());
    });
}
