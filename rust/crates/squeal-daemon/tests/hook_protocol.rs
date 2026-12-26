//! All fixtures in this target take CHILDREN before spawning. Even a CLOEXEC
//! lock or script writer can survive until an unrelated fork execs. The live
//! Linux subreaper also needs sole ownership of the process's children.
static CHILDREN: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// The lock guards no data, so a test that failed with it costs no other one.
fn alone() -> std::sync::MutexGuard<'static, ()> {
    CHILDREN.lock().unwrap_or_else(|e| e.into_inner())
}

mod common;
mod dev_hook;
mod live;
#[path = "common/poll.rs"]
mod poll;
#[path = "common/said.rs"]
mod said;
mod suspension;
mod waiter_lock;
