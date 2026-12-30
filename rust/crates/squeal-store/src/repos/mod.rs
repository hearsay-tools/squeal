//! Readers of `store.sqlite` records, each as TypeScript's repository reads them
//! (`src/core/store/repos/`), for the commands of spec 032 D10: a worktree and its daemon, the
//! registered consumers, a revision, a consumer's registration (`revision-registered:` meta), the
//! test-file keys, the daemon's liveness and the shell's session. Each takes a
//! [`Snapshot`](crate::Snapshot) of the
//! main store, selects its columns by name and fails, naming the column, where TypeScript's codec
//! (`src/core/store/codec.ts`) throws.

mod codec;
mod consumers;
mod liveness;
mod registered;
mod revisions;
mod shell;
mod test_files;
mod unlooked;
mod worktrees;

pub use consumers::{Consumer, ConsumerRecord, consumers};
pub use liveness::{DaemonLiveness, HEARTBEAT_GRACE_INTERVALS, daemon_liveness, worktree_liveness};
pub use registered::{Registration, registered_meta_key, registration, slot};
pub use revisions::{Revision, Trigger, latest_revision, revision};
pub use shell::{ShellSession, wait_consumer};
pub use test_files::{
    KEY_REVISION, PendingPhase, TestFileKey, TestFileRef, test_file_id, test_file_keys,
};
pub use unlooked::{unlooked, unlooked_meta_key};
pub use worktrees::{DaemonRecord, DaemonToken, WorktreeRecord, worktree};
