use super::{Namespace, Scratch, check, geteuid, optional, private, private_dir};
use std::fs::{self, DirBuilder};
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt};
use std::path::PathBuf;

impl Scratch {
    pub(super) fn socket_path(&self) -> io::Result<PathBuf> {
        let dir = self.socket_dir()?;
        if let Err(e) = DirBuilder::new().mode(0o700).create(&dir)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            return Err(e);
        }
        private_dir(&dir)?;
        let path = dir.join(format!("squeal-{}.sock", self.id));
        check(path.as_os_str().len() < 104, &path)?;
        if let Some(stat) = optional(&path)? {
            check(
                stat.file_type().is_socket() && stat.nlink() == 1 && private(&stat, 0o600),
                &path,
            )?;
        }
        Ok(path)
    }

    fn socket_dir(&self) -> io::Result<PathBuf> {
        if let Some(runtime) = &self.runtime {
            super::git::directory(runtime, Namespace::Live)?;
            return Ok(runtime.join("squeal"));
        }
        // macOS /tmp is a symlink. Never use a worktree's TMPDIR here.
        let tmp = fs::canonicalize("/tmp")?;
        let stat = fs::symlink_metadata(&tmp)?;
        check(
            stat.is_dir() && stat.uid() == 0 && stat.mode() & 0o1000 != 0,
            &tmp,
        )?;
        let prefix = match self.ns {
            Namespace::Development => "squeal-dev",
            Namespace::Live => "squeal",
        };
        Ok(tmp.join(format!("{prefix}-{}", geteuid().as_raw())))
    }
}
