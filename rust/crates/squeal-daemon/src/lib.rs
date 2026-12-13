//! Development clone daemon (032 D12). No live-store writer.

pub const VERSION: &str = env!("SQUEAL_VERSION");

pub mod ledger;
pub mod scratch;
pub mod socket;
pub mod writer;

#[cfg(feature = "daemon-allocator")]
pub mod allocator;
