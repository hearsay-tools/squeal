use super::*;
use squeal_hooks::{
    Event,
    Harness::*,
    Prepare,
    header::{self, RenderError},
};
use squeal_json::to_string;

#[path = "registration.rs"]
mod registration;

fn prepare(event: Event) -> Prepare {
    Prepare {
        generation: None,
        started_ms: 123,
        process: None,
        command: "'📦/cli'".into(),
        skill: Some("/📚/SKILL.md".into()),
        event,
    }
}

fn start(source: &str) -> Event {
    Event::Start {
        source: Some(source.into()),
    }
}

fn emit(h: Harness, p: &Prepare, entry: &str, result: Result<JsString, RenderError>) -> String {
    let mut options = Options::new(h, p.command.clone(), |_| None);
    options.skill = p.skill.clone();
    let input = match &p.event {
        Event::PreInvocation { first } => object! {
            "conversationId" => "s",
            "hookEventName" => "PreInvocation",
            "cwd" => "/repo",
            "invocationNum" => i64::from(!first)
        },
        Event::Start { .. } if h == Antigravity => object! {
            "conversationId" => "s",
            "hookEventName" => "SessionStart",
            "cwd" => "/repo"
        },
        Event::Start { source } | Event::SubagentStart { source } => object! {
            "session_id" => "s",
            "hook_event_name" => "SessionStart",
            "cwd" => "/repo",
            "source" => source.as_ref(),
            "agent_id" => matches!(p.event, Event::SubagentStart { .. }).then_some("child")
        },
        _ => object! {
            "session_id" => "s",
            "hook_event_name" => "event",
            "cwd" => "/repo"
        },
    };
    let refused = result.is_err();
    let mut f = Fixture {
        reply: Some(match result {
            Ok(text) => text.into(),
            Err(RenderError::Incomplete) => object! {"fault"=>true},
            Err(other) => panic!("unexpected render failure {other:?}"),
        }),
        held: true,
        ..Fixture::default()
    };
    assert_eq!(run(entry, &to_string(&input), &options, &mut f), 0);
    assert!(f.stderr.is_empty());
    if refused {
        assert_eq!(f.receipt, ["prepare", "abandon", "close", "sent"]);
        assert!(f.stdout.is_empty());
        return String::new();
    }
    assert_eq!(
        f.receipt,
        ["prepare", "stdout", "ok", "commit", "close", "sent"]
    );
    let out = parse(std::str::from_utf8(&f.stdout).unwrap()).unwrap();
    let text = if h == Antigravity {
        &out["injectSteps"].as_array().unwrap()[0]["systemMessage"]["systemMessage"]
    } else {
        &out["hookSpecificOutput"]["additionalContext"]
    };
    text.as_str().unwrap().into()
}

fn boundary(h: Harness, p: &Prepare, entry: &str, primer: bool, skill: bool) {
    let mut tail = String::new();
    if skill {
        let path = p.skill.as_ref().unwrap().as_str().unwrap();
        tail.push_str(&format!(
            "\n\nSqueal's skill for this session, kept across plugin updates: `{path}`."
        ));
    }
    if primer {
        tail.push_str("\n\n");
        tail.push_str(header::primer(h, &p.command).as_str().unwrap());
    }
    let limit = if h == Codex { 8000 } else { 10000 };
    let room = limit - tail.encode_utf16().count();
    assert_eq!(registration_budget(h, p, primer).unwrap(), room);
    for n in [room - 1, room, room + 1] {
        let head = format!("{}🎯", "h".repeat(n - 2));
        let result = registration_with_tail(h, p, primer, |max| {
            assert_eq!(max, room);
            Ok(head.clone().into())
        });
        let old = header::with_tail(h, &p.command, primer, |_| Ok(head.clone().into()));
        if n <= room {
            assert_eq!(result.as_ref().unwrap(), old.as_ref().unwrap());
            assert_eq!(emit(h, p, entry, result), format!("{head}{tail}"));
        } else {
            assert!(matches!(result, Err(RenderError::Incomplete)));
            if h != ClaudeCode {
                let cut = emit(h, p, entry, old);
                assert!(cut.contains("SQUEAL · cut to fit"));
                assert!(cut.ends_with(&tail));
            }
        }
    }
}

#[test]
fn exact_fit_and_neighbors_through_the_actual_shell() {
    for h in SHELLS {
        let mut p = prepare(start("startup"));
        boundary(h, &p, "session-start", true, h != ClaudeCode);
        p.skill = None;
        boundary(h, &p, "session-start", true, false);
    }
    boundary(
        Codex,
        &prepare(start("resume")),
        "session-start",
        false,
        true,
    );
    let child = prepare(Event::SubagentStart { source: None });
    boundary(Codex, &child, "subagent-start", true, true);
    // Same Prepare, different raw entry. Budget for the larger tail.
    boundary(Codex, &child, "session-start", false, true);
    let text = registration_with_tail(Codex, &child, false, |max| Ok("x".repeat(max).into()));
    assert_eq!(
        emit(Codex, &child, "subagent-start", text).len(),
        registration_budget(Codex, &child, false).unwrap()
    );
}

#[test]
fn missing_prompt_and_tool_repeat_use_the_stored_bit() {
    for (h, entry, event) in [
        (
            Codex,
            "user-prompt-submit",
            Event::Prompt { interactive: true },
        ),
        (Codex, "post-tool-use", Event::PostToolUse),
        (
            Antigravity,
            "pre-invocation",
            Event::PreInvocation { first: true },
        ),
        (
            Antigravity,
            "pre-invocation",
            Event::PreInvocation { first: false },
        ),
    ] {
        let p = prepare(event);
        for primer in [true, false] {
            boundary(h, &p, entry, primer, primer);
        }
    }
}

#[test]
fn maximum_command_uses_the_actual_unnamed_primer_and_full_skill() {
    let mut p = prepare(start("startup"));
    p.skill = Some("📚".repeat(2048).into());
    p.command = "📦".repeat(4096).into();
    assert!(
        !header::primer(Codex, &p.command)
            .as_str()
            .unwrap()
            .contains('📦')
    );
    boundary(Codex, &p, "session-start", true, true);
}

#[test]
fn shims_retain_shared_registration_limits_and_bytes() {
    for (h, event) in [(Pi, Event::Run), (OpenCode, Event::Register)] {
        let mut p = prepare(event);
        if h == OpenCode {
            p.skill = None;
        }
        for bit in [true, false] {
            let render = |max| Ok::<JsString, RenderError>("x".repeat(max).into());
            let shared = header::with_tail(h, &p.command, bit, render).unwrap();
            assert_eq!(shared.len_utf16(), 10_000);
            assert_eq!(registration_with_tail(h, &p, bit, render).unwrap(), shared);
        }
    }
}

#[test]
fn unprimed_tool_cannot_pay_for_a_head_that_triggers_an_unbudgeted_skill() {
    let p = prepare(Event::PostToolUse);
    let suffix = "\n\nSqueal runs this repository's checks.";
    let text = registration_with_tail(Codex, &p, false, |max| {
        Ok(format!("{}{suffix}", "x".repeat(max - suffix.len())).into())
    });
    assert!(matches!(text, Err(RenderError::Incomplete)));
}

#[test]
fn a_split_primer_must_not_move_the_skill_line_or_make_it_disappear() {
    let mut p = prepare(Event::PostToolUse);
    p.command = "'one\ntwo'".into();
    let text = registration_with_tail(Codex, &p, true, |_| Ok("header".into()));
    assert!(matches!(text, Err(RenderError::Incomplete)));
    p.skill = None;
    let text = registration_with_tail(Codex, &p, true, |_| Ok("header".into())).unwrap();
    assert_eq!(
        emit(Codex, &p, "post-tool-use", Ok(text.clone())),
        text.as_str().unwrap()
    );
}
