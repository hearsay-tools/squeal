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
mod leave_mark;
mod lifecycle;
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
