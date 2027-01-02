//! One worktree's validation state (032 D12).

/// In a question about a test that has no key as long as somebody writes in a
/// folder that it lists: whichever key it gets then.
pub const ANY_KEY: &str = "*";

pub mod assembly;
pub mod folder;
pub mod install;
pub mod keying;
pub mod listing;
pub mod outcomes;
pub mod paths;
mod quick;
pub mod revision;
