//! Private, atomic file marks. Keep the old descriptor (not the flock)
//! across Git so even replacement with identical bytes is distinguishable.
use super::Mark;
use crate::scratch::Scratch;
use rustix::process::geteuid;
use squeal_keys::digest::sha256_hex;
use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Read, Write},
    os::unix::fs::{MetadataExt, OpenOptionsExt},
    path::PathBuf,
};

pub(super) struct Slot<'a> {
    scratch: &'a Scratch,
    name: String,
}

pub(super) struct Held {
    pub mark: Mark,
    file: File,
    raw: String,
}

/// The live mark can be the stable's, which has the mode that its umask left:
/// 0664 under 002, 0640 under 027 (032-770). As for the store beside it, only
/// one that everybody may write is refused.
fn private(m: &Metadata, owner: u32, live: bool) -> io::Result<()> {
    let umasked = if live { 0o064 } else { 0 };
    if !m.is_file()
        || m.uid() != owner
        || m.mode() & 0o7777 & !umasked != 0o600
        || m.nlink() != 1
        || m.len() > 4096
    {
        return Err(io::Error::other("unsafe scratch stop mark"));
    }
    Ok(())
}

impl<'a> Slot<'a> {
    pub fn new(scratch: &'a Scratch, id: &str) -> Self {
        if scratch.is_live() {
            return Self {
                scratch,
                name: format!("{id}.sqlite.stopped"),
            };
        }
        let digest = sha256_hex(&[scratch.clone_id().as_bytes(), b"\0", id.as_bytes()]);
        Self {
            scratch,
            name: format!("stop-{digest}.json"),
        }
    }
    fn path(&self) -> io::Result<PathBuf> {
        if self.scratch.is_live() {
            // Live hooks and the CLI must observe the same worktree stop,
            // independently of the caller's XDG_RUNTIME_DIR.
            self.scratch.database(squeal_store::StoreKind::Main)?;
            let locks = self.scratch.common_dir().join("squeal/locks");
            match locks.symlink_metadata() {
                Ok(m) if m.is_dir() && m.uid() == geteuid().as_raw() && m.mode() & 0o002 == 0 => (),
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                _ => return Err(io::Error::other("unsafe live locks directory")),
            }
            return Ok(locks.join(&self.name));
        }
        Ok(self.scratch.socket()?.with_file_name(&self.name))
    }
    pub fn read(&self) -> io::Result<Option<Held>> {
        let path = self.path()?;
        // A stop is still deciding whether it can publish a durable mark.
        // Never lift the old one or authorize a hook on provisional evidence.
        if self.scratch.is_live() {
            match OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(path.with_extension("stopping"))
            {
                Ok(lock) => {
                    private(&lock.metadata()?, geteuid().as_raw(), true)?;
                    lock.try_lock_shared()?;
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => (),
                Err(e) => return Err(e),
            }
        }
        let named = match path.symlink_metadata() {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            m => m?,
        };
        private(&named, geteuid().as_raw(), self.scratch.is_live())?;
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(path)?;
        let m = file.metadata()?;
        private(&m, geteuid().as_raw(), self.scratch.is_live())?;
        if (m.dev(), m.ino()) != (named.dev(), named.ino()) {
            return Err(io::Error::other("stop replaced on open"));
        }
        let mut raw = String::new();
        (&file).take(4097).read_to_string(&mut raw)?;
        if raw.len() > 4096 {
            return Err(io::ErrorKind::InvalidData.into());
        }
        Ok(Some(Held {
            mark: Mark::decode(&raw)?,
            file,
            raw,
        }))
    }
    /// Replace under the *current* mark's flock. A crash before rename
    /// preserves the original and may leave an unrelated private temp file.
    pub fn change(&self, prior: &Held, replacement: Option<&str>) -> io::Result<()> {
        let current = self.read()?.ok_or(io::ErrorKind::NotFound)?;
        if !prior.same(&current)? {
            return Err(io::Error::other("stop replaced during mutation"));
        }
        let path = self.path()?;
        let Some(raw) = replacement else {
            return fs::remove_file(path);
        };
        let temp = path.with_extension(format!("{}.tmp", crate::primitives::random_hex()?));
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&temp)?;
        private(
            &file.metadata()?,
            geteuid().as_raw(),
            self.scratch.is_live(),
        )?;
        file.write_all(raw.as_bytes())?;
        fs::rename(temp, path)
    }
}
impl Held {
    pub fn lock(&self) -> io::Result<()> {
        self.file.try_lock().map_err(io::Error::from)
    }
    pub fn same(&self, other: &Self) -> io::Result<bool> {
        let a = self.file.metadata()?;
        let b = other.file.metadata()?;
        Ok((a.dev(), a.ino()) == (b.dev(), b.ino()) && self.raw == other.raw)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn private_file_of_a_different_owner_is_rejected() {
        let f = tempfile::NamedTempFile::new().unwrap();
        let m = f.as_file().metadata().unwrap();
        let uid = super::geteuid().as_raw();
        assert!(super::private(&m, uid, false).is_ok());
        assert!(super::private(&m, uid ^ 1, false).is_err());
    }
}
