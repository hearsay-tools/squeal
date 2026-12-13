use squeal_hooks::{Action, Generation, Hook};
use squeal_json::{Value, array};

const G: &str = "g0123456789abcdef0123456789abcdef";

#[test]
fn only_pinned_main_compact_or_reload_can_pair_a_keep() {
    let packet = |h: &str, agent: &str, event: Value, pin: Value, suffix: Value| {
        array![
            1,
            h,
            "s",
            agent,
            array![
                "prepare",
                pin,
                1,
                Value::Null,
                "sq",
                Value::Null,
                event,
                suffix
            ]
        ]
    };
    for (h, source) in [
        ("claude-code", "compact"),
        ("codex", "reload"),
        ("pi", "reload"),
    ] {
        let value = packet(h, "main", array!["start", source], G.into(), "kept".into());
        let mut hook = Hook::decode(&value).unwrap();
        assert_eq!(hook.encode().unwrap(), value);
        let Action::PrepareKept(p) = &mut hook.action else {
            panic!("lost disposition")
        };
        assert!(p.generation == Some(Generation(G.into())));
        p.generation = None;
        assert!(hook.encode().is_err());
    }
    let reload = array!["start", "reload"];
    for bad in [
        packet("pi", "main", reload.clone(), Value::Null, "kept".into()),
        packet("pi", "main", reload.clone(), G.into(), true.into()),
        packet("pi", "main", reload.clone(), G.into(), "keep".into()),
        packet(
            "pi",
            "main",
            array!["start", "compact"],
            G.into(),
            "kept".into(),
        ),
        packet("pi", "main", array!["run"], G.into(), "kept".into()),
        packet(
            "opencode",
            "main",
            array!["register"],
            G.into(),
            "kept".into(),
        ),
        packet("antigravity", "main", reload, G.into(), "kept".into()),
        packet(
            "codex",
            "child",
            array!["subagentStart", "compact"],
            G.into(),
            "kept".into(),
        ),
        packet(
            "codex",
            "main",
            array!["start", "resume"],
            G.into(),
            "kept".into(),
        ),
    ] {
        assert!(Hook::decode(&bad).is_err());
    }
}
