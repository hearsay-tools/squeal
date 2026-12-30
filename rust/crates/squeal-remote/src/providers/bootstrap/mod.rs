//! SSH bootstrap shared by managed machines (029 D2).
mod abort;
mod bundle_cache;
mod first_copy;
mod git;
mod git_index;
mod git_keeper;
mod git_state;
mod git_tree;
mod node;
mod scripts;
mod ssh_ready;
mod timing;
mod tools;
mod unusable;
pub use abort::BootstrapAborted;
use abort::check;
pub use bundle_cache::{
    SINGLE_THREAD_PACK, create_git_bundle, full_bundle_key, shared_full_bundle,
};
pub use first_copy::{FirstCopy, Since, first_copy};
pub use git_index::{StagedIndex, staged_index};
pub use git_keeper::{GitKeeper, GitPlace, git_keeper, git_place};
pub use git_state::{GitState, git_state_of, local_git_state};
pub use git_tree::{
    GitTree, SendOptions, Sent, ensure_git_tree, remote_git_state, send_git, send_index,
};
pub use node::{NODE_SCRIPT, ensure_node, script_command};
pub use scripts::{INDEX_HASH, INDEX_SCRIPT};
pub use ssh_ready::{SshReadyOptions, wait_for_ssh};
pub use timing::{BOOTSTRAP_DEADLINES, BootstrapDeadlines, pause};
pub use tools::{MISSING_EXIT, missing_tool};
pub use unusable::unusable;
