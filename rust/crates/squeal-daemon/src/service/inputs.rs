//! Validate settings before disrupting an old owner and again after waiting.
use super::{Service, temp};
use crate::socket::{Refusal, Settings};
use rustix::fs::{Access, access};
use std::{ffi::OsStr, io, time::Instant};

impl Service {
    pub(super) fn validate(&self, s: &Settings) -> Result<(), Refusal> {
        self.scratch
            .validate_root(&s.root)
            .map_err(|_| Refusal::Invalid)?;
        if !temp::separate(&s.root, &self.temp) {
            return Err(Refusal::Invalid);
        }
        s.validate_runtime()?;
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

impl Settings {
    // History and private admissions may not have an engine environment yet.
    pub(super) fn validate_literals(&self) -> Result<(), Refusal> {
        self.check_size().map_err(|_| Refusal::TooLarge)?;
        if [&self.root, &self.home, &self.bundle, &self.git, &self.node]
            .iter()
            .any(|path| !path.is_absolute())
            || self
                .env
                .iter()
                .any(|(k, v)| k.is_empty() || k.to_str().is_none() || v.to_str().is_none())
        {
            return Err(Refusal::Invalid);
        }
        Ok(())
    }

    pub(super) fn validate_runtime(&self) -> Result<(), Refusal> {
        if !self.env.contains_key(OsStr::new("PATH")) {
            return Err(Refusal::Invalid);
        }
        self.validate_tools()
    }

    pub(super) fn validate_tools(&self) -> Result<(), Refusal> {
        if !self.bundle.is_file()
            || access(&self.bundle, Access::READ_OK).is_err()
            || [&self.git, &self.node]
                .iter()
                .any(|p| !p.is_file() || access(*p, Access::EXEC_OK).is_err())
        {
            return Err(Refusal::Invalid);
        }
        Ok(())
    }
}

impl crate::hook_presence::Git<'_> {
    /// Probe only after releasing ownership. A timeout is a completed probe
    /// with no clean HEAD. Never retry it or hide a failed cleanup.
    pub(super) fn probe_head(&self, by: Instant) -> io::Result<Option<String>> {
        match self.clean_head(by) {
            Err(e) if e.kind() == io::ErrorKind::TimedOut => Ok(None),
            result => result,
        }
    }
}
