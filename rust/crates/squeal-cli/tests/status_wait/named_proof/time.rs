//! How long it may take, and how often it is asked.
use super::*;

/// It compares the whole tree, so no look on the way asks for it.
#[test]
fn the_daemon_is_asked_once_when_the_named_result_is_there() {
    let r = ready();
    armed(&r);
    let relay = Relay::crowded(&r, |_| true);
    let (child, _) = spawn_via(&r, &relay, &["--wait=30000", FILE]);
    sleep(Duration::from_millis(4200));
    let released = relay.elapsed();
    release(&r);
    let told = ended(child, &relay);
    told.ends(0, "pass");
    assert!(told.looks() >= 4, "{}", told.why);
    let [own] = told.own()[..] else {
        panic!("{}", told.why)
    };
    assert!(own.at > released, "{}", told.why);
}

/// As with a tree that takes long to compare: the wait goes on without the answer. It
/// asks again after a pause, with twice the time, and ends when nothing else moves.
#[test]
fn a_slow_comparison_does_not_hold_the_answer() {
    let r = with(PASS);
    let calm = Instant::now() + Duration::from_secs(4);
    let relay = Relay::crowded(&r, move |step| {
        if step == Step::Asked {
            sleep(Duration::from_millis(1500));
        }
        Instant::now() < calm
    });
    let (child, _) = spawn_via(&r, &relay, &["--wait=20000", FILE]);
    let told = ended(child, &relay);
    told.ends(0, "pass");
    let own = told.own();
    assert_eq!(own.len(), 2, "{}", told.why);
    let mut round = Duration::from_millis(500);
    let mut free = Duration::ZERO;
    for own in own {
        assert!(own.at >= free, "{free:?} {}", told.why);
        let next = told.calls.iter().find(|c| c.at > own.at).unwrap();
        let held = next.at - own.at;
        let (least, most) = (round * 4 / 5, round + Duration::from_millis(900));
        assert!(held > least && held < most, "{held:?} {}", told.why);
        free = own.at + round * 7 / 2;
        round *= 2;
    }
}
