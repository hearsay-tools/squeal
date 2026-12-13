//! One registered worktree, never a lookup by the client's current directory.
use crate::{
    registration::{Handle, evidence::Evidence},
    scratch::Scratch,
    socket::Settings,
};
use squeal_worktree::WorktreeEnv;
use std::{io, time::Instant};

pub struct Owner<'a> {
    scratch: &'a Scratch,
    handle: &'a Handle,
    env: WorktreeEnv,
}

impl<'a> Owner<'a> {
    /// Call on the service's retained handle and settings, outside the registry lock.
    pub fn bind(
        scratch: &'a Scratch,
        handle: &'a Handle,
        s: &Settings,
        registration: &str,
    ) -> io::Result<Self> {
        if registration != handle.incarnation() || !handle.matches(s) {
            return Err(io::ErrorKind::InvalidInput.into());
        }
        scratch.validate_root(&s.root)?;
        let env = WorktreeEnv::new(
            s.root.clone(),
            handle.temp().into(),
            s.home.clone(),
            s.git.clone(),
            Some(s.node.clone()),
            s.env.clone(),
        )?;
        Ok(Self {
            scratch,
            handle,
            env,
        })
    }

    pub fn environment(&self) -> &WorktreeEnv {
        &self.env
    }

    /// Pending lanes only. Never used as the input to a fresh projection.
    pub fn inspect(&self, end: Instant) -> io::Result<Evidence> {
        self.scratch.validate_root(self.env.root())?;
        self.handle.hook_status(end)
    }
}
