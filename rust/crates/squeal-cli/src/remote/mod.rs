//! Remote CLI commands (026 D12, D30). Only the proxy command knows a vendor.
pub mod tunnel;

use crate::Io;
use squeal_worktree::WorktreeEnv;
use std::io;

fn registration(io: &Io<'_>) -> io::Result<WorktreeEnv> {
    WorktreeEnv::new(
        io.cwd.clone(),
        std::env::temp_dir(),
        squeal_presence::host::home_dir().into(),
        "/usr/bin/git".into(),
        None,
        std::env::vars_os().collect(),
    )
}
