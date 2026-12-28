//! 032-1092: an existing session, so no registration asks for the listing.
use super::*;

const READ: &str = r#"import test from 'node:test';
import { existsSync } from 'node:fs';
test('works', async () => {
  if (existsSync('../on')) {
    const name = 'input';
    if (!(await import('./' + name + '.mjs')).default) throw Error('bad input');
  }
});"#;

fn deliver(p: &Pair, mut hook: Hook) -> String {
    let by = Instant::now() + BUDGET;
    loop {
        let reply = call(&p.f, &p.id, hook.clone()).unwrap();
        match reply {
            Reply::Pending { wait, retry_ms } => {
                assert!(Instant::now() < by);
                thread::sleep(Duration::from_millis(retry_ms.into()));
                hook.action = Action::Poll(wait);
            }
            Reply::Answer { report, answer, .. } => {
                if let Some(report) = report {
                    vote(&p.f, &p.id, &hook, report, true);
                }
                return match answer {
                    Answer::Context(t) | Answer::Block(t) | Answer::Continue(t) => {
                        t.as_str().unwrap().into()
                    }
                    Answer::Silent => String::new(),
                    _ => panic!("unexpected answer"),
                };
            }
            _ => panic!("expected a hook answer"),
        }
    }
}

fn missed(harness: Harness, first: Option<Event>) {
    let p = Pair::new();
    let root = &p.f.settings.root;
    fs::write(root.join("input.mjs"), "export default false;").unwrap();
    fs::write(p.peer.join("input.mjs"), "export default true;").unwrap();
    run(&p.f, &p.id, READ);
    p.settled(root, &p.id);
    let source = Some("startup".into());
    let g = lifecycle(
        &p.f,
        harness,
        "main",
        Origin::Start {
            source: source.clone(),
        },
    );
    let start = event(harness, "main", Some(g), Event::Start { source });
    let text = deliver(&p, start);
    assert!(
        text.contains("registered") && text.contains("Known failures: 0"),
        "{text}"
    );
    let stop = || {
        event(
            harness,
            "main",
            None,
            Event::Stop {
                active: false,
                guarded: false,
            },
        )
    };
    assert_eq!(deliver(&p, stop()), "");
    let reader = matches!(first, Some(Event::SubagentStop { .. }));
    if reader {
        let g = lifecycle(&p.f, harness, "child", Origin::Start { source: None });
        let start = event(
            harness,
            "child",
            Some(g),
            Event::SubagentStart { source: None },
        );
        assert!(deliver(&p, start).contains("registered"));
    }
    p.rests();
    fs::write(root.parent().unwrap().join("on"), "").unwrap();
    fs::write(p.peer.join("x.test.mjs"), READ).unwrap();
    wait(|| p.seen()["missed"].as_bool() == Some(true));
    assert!(p.asleep());
    if let Some(first) = first {
        if reader {
            // No poll and no report for a reader. The parent hears the failure.
            let stop = event(harness, "child", None, first);
            assert!(matches!(
                call(&p.f, &p.id, stop).unwrap(),
                Reply::Answer {
                    generation: Some(_),
                    report: None,
                    answer: Answer::Silent
                }
            ));
        } else {
            let text = deliver(&p, event(harness, "main", None, first));
            assert!(!text.contains(CONFIRMED), "{text}");
        }
        // Wait for the failure in the store alone. No command to the owner
        // between this hook and Stop may start the missing listing for it.
        let wt = squeal_store::layout::worktree_id_of_real_path(root.to_str().unwrap());
        wait(|| {
            writer::snapshot(&p.f.service.scratch, StoreKind::Main, |tx| {
                tx.prepare("SELECT 1 FROM known_states WHERE worktree_id=? AND outcome='fail'")?
                    .exists([&wt])
            })
            .unwrap()
        });
    }
    let text = deliver(&p, stop());
    assert!(
        text.contains("PASS -> FAIL") && text.contains("x.test.mjs"),
        "Stop: {text:?}"
    );
}

#[test]
#[ignore = "requires paired Node executables"]
fn existing_tool_turn() {
    missed(
        Harness::ClaudeCode,
        Some(Event::PostToolBatch { edited: false }),
    );
    missed(Harness::Codex, Some(Event::PostToolUse));
}

#[test]
#[ignore = "requires paired Node executables"]
fn existing_prompt_turn() {
    for h in [Harness::ClaudeCode, Harness::Codex] {
        missed(h, Some(Event::Prompt { interactive: true }));
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn stop_before_any_other_use() {
    for h in [Harness::ClaudeCode, Harness::Codex] {
        missed(h, None);
    }
}

#[test]
#[ignore = "requires paired Node executables"]
fn reader_stop() {
    missed(
        Harness::ClaudeCode,
        Some(Event::SubagentStop {
            active: false,
            fork: false,
        }),
    );
}
