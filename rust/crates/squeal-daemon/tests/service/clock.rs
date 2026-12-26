//! 032-768: the wall clock jumps under a running daemon, as it does when a
//! computer wakes from sleep. The monotonic clock stands still meanwhile.
use super::*;

const HOURS: i64 = 8 * 3_600_000;

#[test]
fn an_engine_that_looks_stays_alive_when_the_wall_clock_jumps() {
    let f = Fixture::new();
    open(&f.service, &f.settings);
    let id = f.register();
    let root = &f.settings.root;
    let engine = f
        .service
        .registry
        .lock()
        .unwrap()
        .active(root, &id, end())
        .unwrap();
    while engine.handle.last().is_err() {
        assert!(Instant::now() < end(), "no first look");
        std::thread::sleep(Duration::from_millis(5));
    }
    let now = hooks::now().unwrap();
    for at in [now, now + 11 * 60_000, now + HOURS, now - HOURS] {
        let presence = engine.presence(at);
        assert!(
            presence.is_ok_and(|p| p.header.is_alive()),
            "{} s later",
            (at - now) / 1000
        );
    }
}
