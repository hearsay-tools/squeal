use std::time::{Duration, Instant};

/// The caller owns the deadline. A second barrier must not restart its clock.
#[track_caller]
pub fn until(by: Instant, interval_ms: u64, mut done: impl FnMut() -> bool) {
    while !done() {
        assert!(Instant::now() < by, "fixture barrier timed out");
        std::thread::sleep(Duration::from_millis(interval_ms));
    }
}
