//! Normalized, store-independent results for one project's tier (007 D6).
mod errors;
mod events;
mod observed;
mod report;
pub use events::parse_events;
pub use observed::Observed;
pub use report::{BatchReport, CheckResult, FileReport, Focused, Outcome, read_batch};
