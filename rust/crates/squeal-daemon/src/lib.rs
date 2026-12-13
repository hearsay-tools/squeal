//! Development clone daemon (032 D12). No live-store writer.

pub const VERSION: &str = env!("SQUEAL_VERSION");

pub mod inventory;
pub mod journal;
pub mod launch;
pub mod ledger;
pub mod registration;
pub mod scratch;
pub mod socket;
pub mod writer;

#[cfg(feature = "daemon-allocator")]
pub mod allocator;

pub mod results;

#[cfg(feature = "daemon-allocator")]
pub mod service;

pub mod commands;
pub mod consumers;
pub mod context;
pub mod hook_presence;
pub mod hook_read;
pub mod hook_registration;
pub mod invocation;
pub mod lifecycle;
mod observer_data;
mod observer_proof;
pub mod receipts;
pub mod session_roots;
pub mod settlement;
pub mod stop_facts;
pub mod stop_text;
pub mod surfaces;
pub mod test_news;

pub mod delivery;
pub mod hook_view;
pub mod waiter_lock;

#[allow(dead_code)] // 032-190: remove when the private Slow observer joins the service.
mod observer_time;
