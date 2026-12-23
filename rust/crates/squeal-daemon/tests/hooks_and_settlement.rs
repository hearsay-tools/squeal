mod absence;
mod commands;
mod common;
mod consumers;
mod context;
mod delivery;
#[path = "delivery/evidence.rs"]
mod evidence;
mod history_presence;
mod history_wake;
mod hook_presence;
mod hook_registration;
#[path = "common/isolation.rs"]
mod isolation;
mod leave_mark;
mod lifecycle;
#[path = "results/prove.rs"]
mod prove;
mod receipts;
mod recorded_stop;
mod report_limit;
#[path = "results/fixture.rs"]
#[allow(dead_code)]
mod results_fixture;
#[path = "delivery/rig.rs"]
mod rig;
mod session_roots;
mod settlement;
mod stop_text;
mod surfaces;
mod test_news;
mod turn_epoch;

// Run before creating the clone so no sibling fork can retain its lock.
fn isolate_handoff() -> bool {
    isolation::run_exact(std::time::Duration::from_secs(30), |cmd| {
        cmd.env("PATH", "/usr/bin:/bin");
    })
}
