//! One bounded, checksummed snapshot per (harness, session), including its children.
use super::{Id, paths, require};
use rustix::fs::{AtFlags, Mode, OFlags, open, openat, renameat, statat, unlinkat};
use rustix::process::geteuid;
use squeal_hooks::Harness;
use squeal_json::JsString;
use squeal_keys::digest::{hex, sha256};
use squeal_store::StoreKind;
use std::collections::BTreeMap;
use std::fs::{File, Metadata, TryLockError};
use std::io::{self, Read, Write};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const MAX_SLOTS: usize = 1024;
const MAX_BYTES: usize = 64 + 64 * MAX_SLOTS;
const FLAGS: OFlags = OFlags::CLOEXEC
    .union(OFlags::NOFOLLOW)
    .union(OFlags::NONBLOCK);
type Slots = BTreeMap<Id, Id>;

pub(super) struct Key {
    session: Id,
    slot: Id,
    child: bool,
}

impl Key {
    pub fn new(harness: Harness, key: &JsString) -> io::Result<Self> {
        let text = key.as_str().ok_or(io::ErrorKind::InvalidInput)?;
        let (session, child) = text
            .split_once('\0')
            .map_or((text, None), |(s, a)| (s, Some(a)));
        let valid = |s: &str| {
            !s.is_empty()
                && s.len() <= 3072
                && !s.contains(['\n', '\0'])
                && s.encode_utf16().count() <= 1024
        };
        require(valid(session) && child.is_none_or(|a| a != "main" && valid(a)))?;
        Ok(Self {
            session: sha256(&[harness.name().as_bytes(), &[0], session.as_bytes()]),
            slot: sha256(&[text.as_bytes()]),
            child: child.is_some(),
        })
    }

    fn name(&self) -> String {
        format!("roots-v1-{}", hex(&self.session))
    }
}

pub(super) struct Directory {
    path: PathBuf,
    dev: u64,
    ino: u64,
}

fn private(meta: &Metadata, mode: u32) -> bool {
    meta.uid() == geteuid().as_raw() && meta.mode() & 0o7777 == mode
}

fn open_directory(path: &Path) -> io::Result<File> {
    paths::canonical(path)?;
    for component in path.iter() {
        for reserved in [".git", "squeal-sessions", "squeal-dev"] {
            require(!component.eq_ignore_ascii_case(reserved))?;
        }
    }
    let dir = File::from(open(
        path,
        FLAGS | OFlags::DIRECTORY | OFlags::RDONLY,
        Mode::empty(),
    )?);
    require(private(&dir.metadata()?, 0o700))?;
    for kind in StoreKind::ALL {
        require(matches!(
            statat(&dir, kind.file_name(), AtFlags::SYMLINK_NOFOLLOW),
            Err(rustix::io::Errno::NOENT)
        ))?;
    }
    Ok(dir)
}

impl Directory {
    pub(super) fn same_path(&self, path: &Path) -> bool {
        self.path == path
    }
    pub fn new(path: &Path) -> io::Result<Self> {
        let meta = open_directory(path)?.metadata()?;
        Ok(Self {
            path: path.to_owned(),
            dev: meta.dev(),
            ino: meta.ino(),
        })
    }

    // Lock the stable directory, not the snapshot inode that rename will replace.
    // Open separately each time, so two calls in the same process contend too.
    fn locked(&self) -> io::Result<File> {
        let dir = open_directory(&self.path)?;
        let end = Instant::now() + Duration::from_millis(250);
        loop {
            match dir.try_lock() {
                Ok(()) => break,
                Err(TryLockError::WouldBlock) if Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(1))
                }
                Err(e) => return Err(e.into()),
            }
        }
        let meta = dir.metadata()?;
        require(private(&meta, 0o700) && (meta.dev(), meta.ino()) == (self.dev, self.ino))?;
        Ok(dir)
    }

    pub fn get(&self, key: &Key) -> io::Result<Option<Id>> {
        let dir = self.locked()?;
        Ok(read(&dir, key)?.get(&key.slot).copied())
    }

    pub fn update(&self, key: &Key, id: Option<Id>) -> io::Result<()> {
        let dir = self.locked()?;
        let mut slots = read(&dir, key)?;
        match id {
            Some(id) => {
                if slots.insert(key.slot, id) == Some(id) {
                    return Ok(());
                }
                require(slots.len() <= MAX_SLOTS)?;
            }
            None if key.child => {
                if slots.remove(&key.slot).is_none() {
                    return Ok(());
                }
            }
            None if slots.is_empty() => return Ok(()),
            None => slots.clear(),
        }
        if slots.is_empty() {
            unlinkat(&dir, key.name(), AtFlags::empty())?;
        } else {
            replace(&dir, key, slots)?;
        }
        rustix::fs::fsync(&dir)?;
        Ok(())
    }
}

fn read(dir: &File, key: &Key) -> io::Result<Slots> {
    let name = key.name();
    let stat = match statat(dir, &name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => stat,
        Err(rustix::io::Errno::NOENT) => return Ok(Slots::new()),
        Err(e) => return Err(e.into()),
    };
    // Reject even hard links before opening: an unrelated close could drop SQLite locks.
    require(
        rustix::fs::FileType::from_raw_mode(stat.st_mode) == rustix::fs::FileType::RegularFile
            && stat.st_nlink == 1,
    )?;
    let file = File::from(openat(dir, &name, FLAGS | OFlags::RDONLY, Mode::empty())?);
    let meta = file.metadata()?;
    require(meta.is_file() && private(&meta, 0o600) && meta.nlink() == 1)?;
    let mut bytes = vec![];
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    require((128..=MAX_BYTES).contains(&bytes.len()) && bytes.len().is_multiple_of(64))?;
    let (body, checksum) = bytes.split_at(bytes.len() - 32);
    require(body.starts_with(&key.session) && sha256(&[body]) == checksum)?;
    let mut slots = Slots::new();
    let (ids, _) = body[32..].as_chunks::<32>();
    for &[slot, root] in ids.as_chunks::<2>().0 {
        require(slots.insert(slot, root).is_none())?;
    }
    Ok(slots)
}

fn replace(dir: &File, key: &Key, slots: Slots) -> io::Result<()> {
    let mut body = key.session.to_vec();
    for (slot, id) in slots {
        body.extend(slot);
        body.extend(id);
    }
    body.extend(sha256(&[&body]));
    let tmp = format!(".routes-{}", crate::primitives::random_hex()?);
    let mut file = File::from(openat(
        dir,
        &tmp,
        FLAGS | OFlags::CREATE | OFlags::EXCL | OFlags::WRONLY,
        Mode::RUSR | Mode::WUSR,
    )?);
    let result = (|| -> io::Result<()> {
        require(private(&file.metadata()?, 0o600))?;
        file.write_all(&body)?;
        file.sync_all()?;
        renameat(dir, &tmp, dir, key.name())?;
        Ok(())
    })();
    if result.is_err() {
        let _ = unlinkat(dir, &tmp, AtFlags::empty());
    }
    result
}
