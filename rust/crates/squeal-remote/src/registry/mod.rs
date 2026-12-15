//! The user's v1 machine registry. All reads and edits take an explicit file path.
//! [`Registry`] serializes writers. [`WorktreeKey`] identifies a worktree's non-shared
//! machine before acquisition; shared leases instead use [`crate::lease::MachineKey`].
mod claim;
pub mod lock;
mod prune;
mod record;
mod store;
mod sweep;
mod verified;

pub use claim::*;
pub use prune::*;
pub use record::{record_json, with_defaults};
pub use store::*;
pub use sweep::*;
pub use verified::*;
