//! The user's v1 machine registry. All reads and edits take an explicit file path.
mod record;
pub use record::{record_json, with_defaults};
