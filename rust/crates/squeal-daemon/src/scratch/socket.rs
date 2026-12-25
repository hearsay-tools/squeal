use super::{
    Namespace, Scratch, check, geteuid, optional, private_again, private_dir, validate_removable,
};
use std::fs::{self, DirBuilder, Metadata};
use std::io;
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};

impl Scratch {
    /// `socket` checks the clone too. This is the name when the clone is gone.
    pub(crate) fn socket_path(&self) -> io::Result<PathBuf> {
        let dir = self.socket_dir()?;
        if let Err(e) = DirBuilder::new().mode(0o700).create(&dir)
            && e.kind() != io::ErrorKind::AlreadyExists
        {
            let text = format!("{}: {e}", dir.display());
            return Err(io::Error::new(e.kind(), text));
        }
        // Stable shares this folder: only its mode is changed. Below `/tmp`
        // or an open runtime folder others may have come in: refused.
        if private_dir(&dir).is_err() && self.runtime.as_deref().is_some_and(closed) {
            let _ = private_again(&dir);
        }
        private_dir(&dir)?;
        let path = dir.join(format!("squeal-{}.sock", self.id));
        check(path.as_os_str().len() < 104, &path)?;
        if let Some(stat) = optional(&path)? {
            validate(&path, &stat)?;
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

/// `socket_dir` has checked that this folder is ours. Nobody else gets in.
fn closed(runtime: &Path) -> bool {
    fs::symlink_metadata(runtime).is_ok_and(|m| m.mode() & 0o077 == 0)
}

fn validate(path: &Path, stat: &Metadata) -> io::Result<()> {
    validate_removable(path, stat, |m| m.file_type().is_socket())
}

/// 032-542: a leaving owner unlinks its socket between two looks.
#[cfg(target_os = "linux")]
#[test]
fn an_unlinked_socket_is_absent_but_its_replacement_must_be_safe() {
    use std::os::unix::{fs::OpenOptionsExt, fs::PermissionsExt, net::UnixListener};

    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("squeal-x.sock");
    let mode = |mode| fs::set_permissions(&path, fs::Permissions::from_mode(mode)).unwrap();
    let bind = |bits| {
        let listener = UnixListener::bind(&path).unwrap();
        mode(bits);
        listener
    };
    // Pin the inode: its zero-link sample does not depend on timing.
    let detached = |bits| {
        let _listener = bind(bits);
        let held = fs::OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_PATH | libc::O_NOFOLLOW)
            .open(&path)
            .unwrap();
        fs::remove_file(&path).unwrap();
        let gone = held.metadata().unwrap();
        assert_eq!(gone.nlink(), 0);
        (gone, held)
    };
    let (gone, _held) = detached(0o600);
    validate(&path, &gone).unwrap();
    {
        let _next = bind(0o600);
        validate(&path, &gone).unwrap();
        mode(0o666);
        assert!(validate(&path, &gone).is_err());
        mode(0o600);
        fs::hard_link(&path, tmp.path().join("link")).unwrap();
        assert!(validate(&path, &gone).is_err());
        assert!(validate(&path, &path.symlink_metadata().unwrap()).is_err());
        fs::remove_file(&path).unwrap();
    }
    fs::write(&path, "").unwrap();
    mode(0o600);
    assert!(validate(&path, &gone).is_err());
    fs::remove_file(&path).unwrap();
    std::os::unix::fs::symlink(tmp.path().join("link"), &path).unwrap();
    assert!(validate(&path, &gone).is_err());
    fs::remove_file(&path).unwrap();
    let (wrong, _held) = detached(0o644);
    assert!(validate(&path, &wrong).is_err());
}
