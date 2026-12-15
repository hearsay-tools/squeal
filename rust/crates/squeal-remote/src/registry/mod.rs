//! The user's v1 machine registry. All reads and edits take an explicit file path.
mod record;
pub use record::{record_json, with_defaults};
pub mod lock;
mod store;
pub use store::*;
mod verified;
pub use verified::*;
mod claim;
pub use claim::*;
mod prune;
pub use prune::*;
mod sweep;
pub use sweep::*;
