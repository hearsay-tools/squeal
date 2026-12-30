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
    pub(super) path: PathBuf,
    dev: u64,
    ino: u64,
    /// How long a change waits for its turn. Without one, 250 ms from each change.
    pub(super) by: Option<Instant>,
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
            by: None,
        })
    }

    fn open(&self) -> io::Result<File> {
        let dir = open_directory(&self.path)?;
        let meta = dir.metadata()?;
        require((meta.dev(), meta.ino()) == (self.dev, self.ino))?;
        Ok(dir)
    }

    // Lock the stable directory, not the snapshot inode that rename will replace.
    // Opened separately each time, so two calls in the same process contend too.
    fn lock(&self, dir: &File) -> io::Result<()> {
        let end = self
            .by
            .unwrap_or_else(|| Instant::now() + Duration::from_millis(250));
        loop {
            match dir.try_lock() {
                Ok(()) => return Ok(()),
                Err(TryLockError::WouldBlock) if Instant::now() < end => {
                    std::thread::sleep(Duration::from_millis(1))
                }
                Err(e) => return Err(e.into()),
            }
        }
    }

    /// No lock: a rename gives a reader the whole old snapshot or the whole new one.
    pub fn get(&self, key: &Key) -> io::Result<Option<Id>> {
        Ok(read(&self.open()?, key)?.get(&key.slot).copied())
    }

    /// Takes the lock to change a route, never to find it as it should be. No disk is waited
    /// for under the lock: the new snapshot is synced before it, the directory after it.
    pub fn update(&self, key: &Key, id: Option<Id>) -> io::Result<()> {
        let dir = self.open()?;
        let seen = read(&dir, key)?;
        let Some(next) = changed(&seen, key, id)? else {
            return Ok(());
        };
        let mut new = Snapshot::write(&dir, key, &next)?;
        self.lock(&dir)?;
        let now = read(&dir, key)?;
        if now != seen {
            // A sibling's change came between. Redone under the lock, so that it ends.
            let Some(next) = changed(&now, key, id)? else {
                return Ok(());
            };
            new = Snapshot::write(&dir, key, &next)?;
        }
        match new {
            Some(new) => new.publish()?,
            None => unlinkat(&dir, key.name(), AtFlags::empty())?,
        }
        dir.unlock()?;
        rustix::fs::fsync(&dir)?;
        Ok(())
    }
}

/// `slots` with the route `id` for `key`, or without it. `None`: they are that already.
fn changed(slots: &Slots, key: &Key, id: Option<Id>) -> io::Result<Option<Slots>> {
    let mut next = slots.clone();
    match id {
        Some(id) => {
            next.insert(key.slot, id);
            require(next.len() <= MAX_SLOTS)?;
        }
        None if key.child => {
            next.remove(&key.slot);
        }
        None => next.clear(),
    }
    Ok((next != *slots).then_some(next))
}

fn read(dir: &File, key: &Key) -> io::Result<Slots> {
    loop {
        if let Some(slots) = read_once(dir, key)? {
            return Ok(slots);
        }
    }
}

/// `None` when the snapshot was replaced or removed meanwhile: only another change does that.
fn read_once(dir: &File, key: &Key) -> io::Result<Option<Slots>> {
    let name = key.name();
    let stat = match statat(dir, &name, AtFlags::SYMLINK_NOFOLLOW) {
        Ok(stat) => stat,
        Err(rustix::io::Errno::NOENT) => return Ok(Some(Slots::new())),
        Err(e) => return Err(e.into()),
    };
    if stat.st_nlink == 0 {
        return Ok(None);
    }
    // Reject even hard links before opening: an unrelated close could drop SQLite locks.
    require(
        rustix::fs::FileType::from_raw_mode(stat.st_mode) == rustix::fs::FileType::RegularFile
            && stat.st_nlink == 1,
    )?;
    let file = match openat(dir, &name, FLAGS | OFlags::RDONLY, Mode::empty()) {
        Ok(file) => File::from(file),
        Err(rustix::io::Errno::NOENT) => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let meta = file.metadata()?;
    if meta.nlink() == 0 {
        return Ok(None);
    }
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
    Ok(Some(slots))
}

/// A synced snapshot under a name nobody reads, removed unless it is published.
struct Snapshot<'a> {
    dir: &'a File,
    tmp: String,
    name: String,
}

impl<'a> Snapshot<'a> {
    /// `None` for no slots: then the snapshot goes.
    fn write(dir: &'a File, key: &Key, slots: &Slots) -> io::Result<Option<Self>> {
        if slots.is_empty() {
            return Ok(None);
        }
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
        let new = Self {
            dir,
            tmp,
            name: key.name(),
        };
        require(private(&file.metadata()?, 0o600))?;
        file.write_all(&body)?;
        file.sync_all()?;
        Ok(Some(new))
    }

    fn publish(self) -> io::Result<()> {
        renameat(self.dir, &self.tmp, self.dir, &self.name)?;
        Ok(())
    }
}

impl Drop for Snapshot<'_> {
    fn drop(&mut self) {
        // After a publish the name is gone already.
        let _ = unlinkat(self.dir, &self.tmp, AtFlags::empty());
    }
}
