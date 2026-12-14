pub use crate::common::git;
use std::time::{Duration, Instant};

#[path = "../common/repo.rs"]
mod seed;
pub use seed::repo;

#[track_caller]
pub fn wait(done: impl FnMut() -> bool) {
    crate::poll::until(Instant::now() + Duration::from_secs(20), 20, done);
}
