use super::check;
use crate::provider::MachineResult;
use std::{
    sync::atomic::AtomicBool,
    thread,
    time::{Duration, Instant},
};
#[derive(Clone, Copy, Debug)]
pub struct BootstrapDeadlines {
    pub node_ms: u64,
    pub bundle_ms: u64,
    pub ssh_ms: u64,
}
pub const BOOTSTRAP_DEADLINES: BootstrapDeadlines = BootstrapDeadlines {
    node_ms: 300_000,
    bundle_ms: 900_000,
    ssh_ms: 120_000,
};
impl Default for BootstrapDeadlines {
    fn default() -> Self {
        BOOTSTRAP_DEADLINES
    }
}
pub fn pause(ms: u64, cancel: Option<&AtomicBool>) -> MachineResult<()> {
    let start = Instant::now();
    let duration = Duration::from_millis(ms);
    loop {
        check(cancel)?;
        let left = duration.saturating_sub(start.elapsed());
        if left.is_zero() {
            return Ok(());
        }
        thread::sleep(left.min(Duration::from_millis(10)));
    }
}
