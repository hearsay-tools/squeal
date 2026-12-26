//! Before driver tests.
use super::*;
use crate::consumers::{Key, Slot};
use squeal_hooks::{Answer, Reply};

fn before(settings: &Settings, harness: Harness, tool: &str, command: Option<&str>) -> Hook {
    let mut call = prepare("main", None);
    call.harness = harness;
    let Action::Prepare(p) = &mut call.action else {
        unreachable!()
    };
    p.started_ms = hooks::now().unwrap();
    p.event = Event::Before {
        tool: tool.into(),
        command: command.map(Into::into),
        cwd: settings.root.to_str().unwrap().into(),
        stays: false,
    };
    call
}

fn send(s: &Service, settings: &Settings, id: &str, hook: Hook) -> Result<Reply, Refusal> {
    let value = s.dispatch(
        Request::Hook {
            root: settings.root.clone(),
            registration: id.into(),
            hook,
        },
        end(),
    )?;
    Ok(Reply::decode(&value).unwrap())
}

#[test]
fn ordinary_tool_needs_no_host_and_answers_on_the_registered_generation() {
    let f = Fixture::new();
    let g = open(&f.service, &f.settings);
    let id = f.register();
    let call = before(&f.settings, Harness::ClaudeCode, "Read", None);
    f.service
        .event(&f.settings.root, &id, &call, end(), |ctx, _| {
            use hooks::drive::{Applied, immediate};
            for action in [
                settlement::Action::CountHold { holds: 0 },
                settlement::Action::Leaving(Some(hooks::now()?)),
            ] {
                assert_eq!(immediate(ctx, action, |_| Ok(true))?, Applied::Done);
            }
            Ok(Miss)
        })
        .unwrap();
    let reply = send(&f.service, &f.settings, &id, call).unwrap();
    assert!(matches!(reply,
        Reply::Answer { generation: Some(seen), report: None, answer: Answer::Silent } if seen == g));
    assert_eq!(state(&f.service, &f.settings), (false, None));
    let wt = squeal_keys::files::worktree_id(f.settings.root.to_str().unwrap());
    writer::snapshot(&f.service.scratch, StoreKind::Main, |tx| {
        let c = Key::new(&wt, "s", "main")?.resolve(tx)?.unwrap();
        assert_eq!(c.turn(tx)?.holds, 1);
        assert!(c.read(tx, Slot::Leaving)?.stored().is_none());
        Ok(())
    })
    .unwrap();
}

fn configure(settings: &mut Settings) {
    settings.node = std::env::var_os("SQUEAL_NODE").unwrap().into();
    settings.bundle = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../plugins/claude-code/dist/cli/squeal.mjs"
    )
    .into();
    settings.home = settings.root.parent().unwrap().into();
    settings.env.insert(
        "PATH".into(),
        squeal_worktree::path_first(&settings.node, None).unwrap(),
    );
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    fs::write(
        settings.root.join("squeal.config.json"),
        format!(
            r#"{{
        "baseline":{{"onStart":"lookup-then-run-missing"}},
        "testCommand":{{"denyWhenCurrent":true}},
        "nodeTest":[{{"name":"app","node":"{node}","include":["**/*.test.mjs"]}}],
        "coverage":{{"enabled":false}}
    }}"#
        ),
    )
    .unwrap();
    fs::create_dir(settings.root.join("node_modules")).unwrap();
    fs::write(settings.root.join(".gitignore"), "node_modules/\n").unwrap();
    fs::write(settings.root.join("x.test.mjs"), PASS).unwrap();
}
const PASS: &str = "import test from 'node:test';test('works',()=>{});";

fn ready(s: &Service, settings: &Settings, id: &str) -> Handle {
    let h = s
        .registry
        .lock()
        .unwrap()
        .active(&settings.root, id, end())
        .unwrap()
        .handle
        .clone();
    wait(|| {
        h.hook_status(end()).is_ok_and(|e| {
            e.files
                .first()
                .is_some_and(|f| f.phase == Some(squeal_scheduler::Phase::Settled))
        })
    });
    h
}

fn state(s: &Service, settings: &Settings) -> (bool, Option<i64>) {
    stored(&s.scratch, settings)
}

fn stored(scratch: &Scratch, settings: &Settings) -> (bool, Option<i64>) {
    let worktree = squeal_keys::files::worktree_id(settings.root.to_str().unwrap());
    writer::snapshot(scratch, StoreKind::Main, |tx| {
        let c = Key::new(&worktree, "s", "main")?.resolve(tx)?.unwrap();
        Ok((
            c.turn(tx)?.idle.is_some(),
            c.read(tx, Slot::TestCommandDenied)?
                .stored()
                .map(|v| v.as_i64().unwrap()),
        ))
    })
    .unwrap()
}

fn command(settings: &Settings, harness: Harness) -> Hook {
    let node = std::env::var("SQUEAL_PEER_NODE").unwrap();
    before(
        settings,
        harness,
        harness.traits().shell_tool,
        Some(&format!("{node} --test x.test.mjs")),
    )
}

#[test]
#[ignore = "requires paired Node executables"]
fn lost_command_output_spends_once_and_resumes() {
    let mut f = Fixture::new();
    configure(&mut f.settings);
    let s = &f.service;
    let id = f.register();
    let h = ready(s, &f.settings, &id);
    let g = open(s, &f.settings);
    assert_eq!(state(s, &f.settings), (true, None));
    let cmd = || {
        send(
            s,
            &f.settings,
            &id,
            command(&f.settings, Harness::ClaudeCode),
        )
        .unwrap()
    };
    let Reply::Answer {
        generation: Some(seen),
        report: None,
        answer: Answer::Deny(text),
    } = cmd()
    else {
        panic!("expected a denial")
    };
    assert!(g == seen);
    assert!(text.as_str().unwrap().contains("x.test.mjs"));
    let rev = h.hook_status(end()).unwrap().revision;
    assert_eq!(state(s, &f.settings), (false, Some(rev)));
    for _ in 0..2 {
        assert!(matches!(
            cmd(),
            Reply::Answer {
                report: None,
                answer: Answer::Silent,
                ..
            }
        ));
        assert_eq!(state(s, &f.settings), (false, Some(rev)));
    }
}

#[path = "before/peek.rs"]
mod peek;

#[path = "before/races.rs"]
mod races;

fn start(s: &Service, settings: &Settings, harness: Harness) -> Generation {
    let source = match harness {
        Harness::Antigravity => "startup",
        _ => "new",
    };
    let hook = Hook {
        harness,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: if harness == Harness::OpenCode {
                Origin::Register
            } else {
                Origin::Start {
                    source: Some(source.into()),
                }
            },
        },
    };
    let value = s
        .dispatch(
            Request::HookLifecycle {
                root: settings.root.clone(),
                hook,
            },
            end(),
        )
        .unwrap();
    let LifecycleReply::Opened(g) = LifecycleReply::decode(&value).unwrap() else {
        panic!("expected a consumer")
    };
    g
}

#[path = "before/adapters.rs"]
mod adapters;

#[path = "before/history.rs"]
mod history;
