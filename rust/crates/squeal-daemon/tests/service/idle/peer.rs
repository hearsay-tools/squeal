use super::*;
use crate::service::hooks::peer_idle::{IdleInput, IdleResume};

fn start(s: &Session<'_>, hook: &Hook) -> IdleInput {
    let stamp = s.read(|tx, c| Ok(c.turn_stamp(tx)?.stamp(None)));
    IdleInput::expected(hook, &stamp).unwrap()
}

fn delayed(s: &Session<'_>, hook: &Hook, input: IdleInput) -> IdleResume {
    let Continue((state, retry)) =
        s.f.service
            .peer_idle(
                &s.f.settings,
                hook,
                input,
                None,
                end(),
                || panic!("quiet poll won"),
                |_, _| unreachable!(),
            )
            .unwrap()
    else {
        panic!("expected delay")
    };
    assert_eq!(retry, 250);
    assert!(state.retention() >= 66);
    state
}

#[test]
fn cancellation_wins_before_rekey_trim() {
    let f = Fixture::new();
    let s = seed(&f, Harness::ClaudeCode, Some(at_k()));
    let hook = s.hook(s.wait());
    let state = delayed(&s, &hook, start(&s, &hook));
    sql(&f, "UPDATE test_file_keys SET key='L'");
    let result = f.service.peer_idle(
        &f.settings,
        &hook,
        IdleInput::Resume(state),
        None,
        end(),
        || false,
        |_, _| unreachable!(),
    );
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert_eq!(s.idle().unwrap().owed, at_k().owed);
}
