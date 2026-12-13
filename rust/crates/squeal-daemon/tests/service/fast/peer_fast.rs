use super::*;
use crate::service::hooks::peer_fast::{Input, Resume};

fn start(f: &Fixture, h: &Hook) -> Input {
    let prior = prior(f, h);
    Input::expected(&prior).unwrap()
}

fn delayed(f: &Fixture, h: &Hook) -> Resume {
    let before = f.service.writers[0].stats().submitted;
    let result = f
        .service
        .peer_fast(
            &f.settings,
            h,
            start(f, h),
            hooks::peer_fast::expiry(h, end()).unwrap(),
            || panic!("early win"),
            |_, _| unreachable!(),
        )
        .unwrap();
    let Continue((state, ms)) = result else {
        panic!("expected delay")
    };
    assert!((1..=100).contains(&ms));
    assert!(state.retained_bytes().unwrap() < 1024);
    assert_eq!(before, f.service.writers[0].stats().submitted);
    state
}

#[test]
fn cancelled_after_delay_never_reserves_or_ends() {
    let h = main(false);
    let f = registered(&h);
    stopped(&f);
    write(&f, PENDING);
    let state = delayed(&f, &h);
    write(&f, "DELETE FROM test_file_keys");
    let before = f.service.writers[0].stats().submitted;
    let result = f.service.peer_fast(
        &f.settings,
        &h,
        Input::Resume(state),
        end(),
        || false,
        |_, _| unreachable!(),
    );
    assert!(matches!(result, Err(Refusal::Conflict)));
    assert_eq!(before, f.service.writers[0].stats().submitted);
    assert!(turn(&f, &h).unwrap().idle.is_none());
}
