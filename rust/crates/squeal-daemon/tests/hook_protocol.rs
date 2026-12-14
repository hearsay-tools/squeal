//! All fixtures in this target take CHILDREN before spawning. Even a CLOEXEC
//! lock or script writer can survive until an unrelated fork execs. The live
//! Linux subreaper also needs sole ownership of the process's children.
static CHILDREN: std::sync::Mutex<()> = std::sync::Mutex::new(());

mod common;
mod dev_hook;
mod live;
#[path = "common/poll.rs"]
mod poll;
mod suspension;
mod waiter_lock;
