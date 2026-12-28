//! 032-356, 032 D16: the shipping CLI against a clone held after bind.
//! The daemon runs in this process through the `dev-harness` fixture
//! `service::serve_live_held`, which pauses after its socket binds and before
//! its writers open. The shipping binary has no such switch.
squeal_daemon::install_daemon_allocator!();

#[cfg(target_os = "linux")]
#[path = "startup/first_edit.rs"]
mod first_edit;
#[cfg(target_os = "linux")]
#[path = "startup/panicked.rs"]
mod panicked;
