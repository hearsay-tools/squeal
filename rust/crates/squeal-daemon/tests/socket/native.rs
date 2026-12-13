use super::protocol::{raw, read, request};
use super::*;
use squeal_hooks::{Action, Event, Harness, Hook, Prepare};
use squeal_json::array;
use std::io::Write;

fn prepare(event: Event) -> Hook {
    Hook {
        harness: Harness::ClaudeCode,
        session: "session".into(),
        agent: "main".into(),
        action: Action::Prepare(Box::new(Prepare {
            generation: None,
            started_ms: 123,
            process: None,
            command: "squeal".into(),
            skill: None,
            event,
        })),
    }
}

#[test]
fn preflight_reaches_the_change_lane_at_tag_twelve() {
    let (tmp, scratch, lock) = fixture();
    let server = Server::bind(&scratch, &lock, Arc::new(Stub)).unwrap();
    server.ready();
    let token = server.incarnation();
    let root = tmp.path().canonicalize().unwrap();
    let hook = prepare(Event::Prompt { interactive: true })
        .encode()
        .unwrap();
    let packet = request(
        12,
        VERSION,
        scratch.clone_id(),
        token,
        3000,
        array![
            root.to_str().unwrap(),
            "/home",
            "/git",
            "/node",
            "/bundle",
            array![],
            array!["preflight", hook]
        ],
    );
    let mut stream = raw(&scratch);
    stream.write_all(&packet).unwrap();
    assert_eq!(
        read(&mut stream),
        array![1, token, false, Refusal::Failed as i64]
    );
    server.close().unwrap();
}
