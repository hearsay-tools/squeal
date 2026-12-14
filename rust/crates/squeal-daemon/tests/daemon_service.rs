#[cfg(feature = "daemon-allocator")]
use squeal_daemon as daemon;
mod allocator;
mod common;
mod invocation;
#[path = "common/isolation.rs"]
mod isolation;
mod launch;
mod native_caller;
mod pair;
#[path = "common/poll.rs"]
mod poll;
mod service;
mod socket;
#[cfg(feature = "daemon-allocator")]
#[path = "common/settings.rs"]
mod test_settings;
