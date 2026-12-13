//! Validate settings before disrupting an old owner and again after waiting.
use super::{Service, temp};
use crate::socket::{Refusal, Settings};
use rustix::fs::{Access, access};
use std::ffi::OsStr;

// PathBuf equality normalizes some spellings. HOME, execPath and PATH
// construction can expose the exact spelling even at the same inode.
pub(super) fn identical(a: &Settings, b: &Settings) -> bool {
    a.root.as_os_str() == b.root.as_os_str()
        && a.home.as_os_str() == b.home.as_os_str()
        && a.git.as_os_str() == b.git.as_os_str()
        && a.node.as_os_str() == b.node.as_os_str()
        && a.bundle.as_os_str() == b.bundle.as_os_str()
        && a.env == b.env
}

impl Service {
    pub(super) fn validate(&self, s: &Settings) -> Result<(), Refusal> {
        self.scratch
            .validate_root(&s.root)
            .map_err(|_| Refusal::Invalid)?;
        if !temp::separate(&s.root, &self.temp)
            || !s.env.contains_key(OsStr::new("PATH"))
            || !s.bundle.is_file()
            || access(&s.bundle, Access::READ_OK).is_err()
            || [&s.git, &s.node]
                .iter()
                .any(|p| !p.is_file() || access(*p, Access::EXEC_OK).is_err())
        {
            return Err(Refusal::Invalid);
        }
        squeal_worktree::WorktreeEnv::new(
            s.root.clone(),
            self.temp.clone(),
            s.home.clone(),
            s.git.clone(),
            Some(s.node.clone()),
            s.env.clone(),
        )
        .map_err(|_| Refusal::Invalid)?;
        Ok(())
    }
}
