use super::*;
use squeal_hooks::{Event, Harness::*, Prepare, header};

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

#[test]
fn codex_start_reserves_both_paragraphs_before_rendering() {
    let p = prepare(Event::Start {
        source: Some("startup".into()),
    });
    let primer = header::primer(Codex, &p.command);
    let tail = format!(
        "\n\nSqueal's skill for this session, kept across plugin updates: `/📚/SKILL.md`.\n\n{}",
        primer.as_str().unwrap()
    );
    let room = 8000 - tail.encode_utf16().count();
    assert_eq!(registration_budget(Codex, &p, true).unwrap(), room);
    let head = format!("{}🎯", "h".repeat(room - 2));
    let text = registration_with_tail(Codex, &p, true, |max| {
        assert_eq!(max, room);
        Ok(head.clone().into())
    })
    .unwrap();
    let mut options = Options::new(Codex, p.command, |_| None);
    options.skill = p.skill;
    let mut f = Fixture {
        reply: Some(text.into()),
        held: true,
        ..Fixture::default()
    };
    let input =
        r#"{"session_id":"s","hook_event_name":"SessionStart","cwd":"/repo","source":"startup"}"#;
    assert_eq!(run("session-start", input, &options, &mut f), 0);
    let expected = object! {"hookSpecificOutput" => object! {"hookEventName"=>"SessionStart", "additionalContext"=>format!("{head}{tail}")}};
    assert_eq!(f.stdout, squeal_json::to_string(&expected).as_bytes());
}
