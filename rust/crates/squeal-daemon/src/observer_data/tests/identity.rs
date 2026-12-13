use super::*;

#[test]
fn changing_any_component_breaks_the_original_binding() {
    let mut case = Case::new();
    let expected = case.original().unwrap().binding();
    let other_clone = Original::new(
        "1123456789abcdef",
        &case.settings,
        &case.hook,
        &case.policy,
        &case.turn,
        case.clock,
    )
    .unwrap();
    assert!(other_clone.binding() != expected);
    for turn in [&case.rotated, &Case::new().turn] {
        let changed = Original::new(
            CLONE,
            &case.settings,
            &case.hook,
            &case.policy,
            turn,
            case.clock,
        )
        .unwrap();
        assert!(changed.binding() != expected);
    }
    let settings = case.settings.clone();
    for change in 0..5 {
        match change {
            0 => case.settings.git.push("."),
            1 => case.settings.node.push("."),
            2 => case.settings.bundle.push("."),
            3 => case.settings.env = [("Ab".into(), "".into())].into(),
            _ => case.settings.env = [("A".into(), "b".into())].into(),
        }
        assert!(case.original().unwrap().binding() != expected);
        case.settings = settings.clone();
    }
    let hook = case.hook.clone();
    for change in 0..4 {
        let Action::Prepare(p) = &mut case.hook.action else {
            unreachable!()
        };
        match change {
            0 => p.command = "sq ".into(),
            1 => p.skill = Some("skill".into()),
            2 => p.process = Some(Process::Pid(33)),
            _ => case.hook.harness = Harness::Antigravity,
        }
        assert!(case.original().unwrap().binding() != expected);
        case.hook = hook.clone();
    }
    let e = case.clock;
    for change in 0..6 {
        match change {
            0 => case.clock.domain.boot[1] ^= 1,
            1 => case.clock.domain.dev ^= 1,
            2 => case.clock.domain.ino ^= 1,
            3 => case.clock.epoch_ms += 1,
            4 => case.clock.origin_ns += 1,
            _ => {
                case.clock.started_ms -= 1;
                assert!(case.original().is_none());
                let Action::Prepare(p) = &mut case.hook.action else {
                    unreachable!()
                };
                p.started_ms -= 1;
            }
        }
        let changed = case.original().unwrap();
        assert!(changed.binding() != expected);
        if change < 3 {
            assert!(changed.sample().is_none());
        }
        case.clock = e;
    }
    case.hook = hook;
    case.policy.policy.insert("extra", true);
    assert!(case.original().unwrap().binding() != expected);
    case.settings.root.push(".");
    assert!(case.original().is_none());
}

#[test]
fn only_the_normalized_unpinned_native_slow_entry() {
    let mut case = Case::new();
    let base = case.hook.clone();
    for event in [Event::StopSlow { guarded: true }, Event::Interrupt] {
        let Action::Prepare(p) = &mut case.hook.action else {
            unreachable!()
        };
        p.event = event;
        assert!(case.original().is_none());
    }
    case.hook = base.clone();
    let Action::Prepare(p) = &mut case.hook.action else {
        unreachable!()
    };
    p.generation = Some(case.turn.consumer().generation().clone());
    assert!(case.original().is_none());
    case.hook.action = Action::Poll(squeal_hooks::WaitId(format!("w{SERVER}")));
    assert!(case.original().is_none());
    case.hook = base;
    case.hook.session = "other".into();
    assert!(case.original().is_none());
}

#[test]
fn exact_opening_limit_after_escaping() {
    let mut case = Case::new();
    let overhead = parameters(&case.settings, &case.hook, case.clock)
        .unwrap()
        .len()
        - 1;
    let size = ROOM - overhead;
    let mut text = "a".repeat(size - 2);
    text.push('"');
    case.settings.env = [("A".into(), text.clone().into())].into();
    assert!(case.original().is_some());
    text.push('a');
    case.settings.env = [("A".into(), text.into())].into();
    assert!(case.original().is_none());
    for k in ["", "a=b", "A\0"] {
        case.settings.env = [(k.into(), "ok".into())].into();
        assert!(case.original().is_none());
    }
}
