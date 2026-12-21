//! 032-384: the private JS shapes. Tags 18 and 19 admit Pi and OpenCode only,
//! with an exact pin; tag 17 is the Rust bind's literal settings and phase.
use super::*;
use squeal_hooks::{Action, Event, Harness, Lifecycle, Origin, Prepare};

fn decode(tag: u8, params: Value) -> io::Result<Request> {
    let token = "ab".repeat(16);
    let body = array![
        1,
        VERSION,
        "clone",
        &token,
        now_ms().unwrap() + 5000,
        params
    ];
    Request::decode(tag, &body, "clone", &token).map(|(r, _)| r)
}
/// Ping for JS hosts; a shell host's own SessionStart otherwise (valid on
/// tag 9's sibling routes, so only the harness can refuse it here).
fn ping(harness: Harness) -> Value {
    let event = match harness {
        Harness::Pi | Harness::OpenCode => Event::Ping,
        _ => Event::Start { source: None },
    };
    let prepare = Prepare {
        generation: None,
        started_ms: 1,
        process: None,
        command: "squeal".into(),
        skill: None,
        event,
    };
    let hook = Hook {
        harness,
        session: "s".into(),
        agent: "main".into(),
        action: Action::Prepare(Box::new(prepare)),
    };
    hook.encode().unwrap()
}
fn open(harness: Harness) -> Value {
    let hook = Hook {
        harness,
        session: "s".into(),
        agent: "main".into(),
        action: Lifecycle::Open {
            process: None,
            origin: match harness {
                Harness::OpenCode => Origin::Register,
                _ => Origin::Start {
                    source: Some("startup".into()),
                },
            },
        },
    };
    hook.encode().unwrap()
}

#[test]
fn history_hooks_need_a_js_harness_and_an_exact_epoch() {
    let epoch = format!("h{}", "c".repeat(32));
    for harness in [Harness::Pi, Harness::OpenCode] {
        let ok = decode(HISTORY_HOOK, array!["/root", &epoch, ping(harness)]);
        assert!(matches!(ok, Ok(Request::HistoryHook { .. })));
    }
    let engine = "c".repeat(32);
    for (pin, payload) in [
        (engine.as_str(), ping(Harness::Pi)),
        ("h00", ping(Harness::Pi)),
        (epoch.as_str(), ping(Harness::ClaudeCode)),
        (epoch.as_str(), ping(Harness::Codex)),
    ] {
        assert!(decode(HISTORY_HOOK, array!["/root", pin, payload]).is_err());
    }
}

#[test]
fn pinned_opens_take_an_engine_or_an_epoch_never_another_shape() {
    for pin in ["c".repeat(32), format!("h{}", "c".repeat(32))] {
        let request = decode(PINNED_OPEN, array!["/root", &pin, open(Harness::OpenCode)]);
        assert!(matches!(request, Ok(Request::PinnedOpen { target, .. }) if target == pin));
    }
    for pin in ["C".repeat(32), "h".into(), format!("g{}", "c".repeat(32))] {
        assert!(decode(PINNED_OPEN, array!["/root", &pin, open(Harness::Pi)]).is_err());
    }
    let pin = "c".repeat(32);
    assert!(decode(PINNED_OPEN, array!["/root", &pin, open(Harness::Codex)]).is_err());
}

#[test]
fn bind_carries_a_js_harness_and_a_known_phase() {
    let settings = crate::test_settings::settings(std::path::Path::new("/root"));
    let params = |h: &str, p: &str| settings.params(array![h, p]).unwrap();
    for (h, p) in [("pi", "open"), ("opencode", "prepare"), ("pi", "end")] {
        let request = decode(BIND, params(h, p));
        assert!(
            matches!(request, Ok(Request::Bind { phase, .. }) if phase.name() == p),
            "{h} {p}"
        );
    }
    for (h, p) in [("codex", "open"), ("pi", "later"), ("claude-code", "end")] {
        assert!(decode(BIND, params(h, p)).is_err(), "{h} {p}");
    }
}
