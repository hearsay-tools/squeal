//! Read-only access to the three stores (spec 032 D8).
//!
//! [`read`] opens a store read-only, refuses a `user_version` other than 1 with a message naming
//! the store, and runs one short read transaction, retrying a busy store for up to 5 s
//! ([`READ_RETRY`]). Inside it a [`Snapshot`] selects columns by name, so extra columns are
//! ignored, and reads a missing lazy table as empty ([`StoreKind::is_lazy`]). Nothing here writes,
//! checkpoints or migrates a store. [`decode`] decodes the encoded columns of spec 032 D5 and
//! [`dump`] prints every row as `test/contracts/store/rows.jsonl` does. [`layout`] finds the
//! worktree root, the git common dir, the store paths and the worktree and clone ids.

pub mod decode;
pub mod dump;
mod error;
pub mod failed_runners;
mod kind;
pub mod layout;
mod not_run;
mod read;
pub mod read_only;
pub mod repos;
pub mod result_set;
mod unmade;
mod value;
pub mod withdrawn;

/// `meta` keys `git-moved:<worktree id>`: when each part of what the keys hold
/// of the repository last changed (032-1266). Text for `status`, never a proof.
pub const GIT_MOVES: &str = "git-moved:";

pub use error::StoreError;
pub use kind::StoreKind;
pub use not_run::stored_not_run;
#[cfg(feature = "test-read-setup")]
pub use read::read_with_setup;
pub use read::{
    BUSY_TIMEOUT, READ_RETRY, ReadOptions, SCHEMA_VERSION, Snapshot, read, read_with, unsynced,
    until,
};
pub use unmade::unmade;
pub use value::{Row, Stored};
