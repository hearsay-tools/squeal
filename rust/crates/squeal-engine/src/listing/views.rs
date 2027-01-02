//! Listing paths are not file paths. Keep only the directory id (None for
//! root) and the two different digests: key names and raw name/kind proof.
use super::{
    Listing,
    inspect::{Entry, Root},
    path,
    scratch::Stamp,
};
use crate::{
    paths::{PathId, validate},
    revision::{Content, Ledger, Staged},
};
use rustix::fs::{AtFlags, Dir, FileType, statat};
use squeal_keys::{
    digest::hex,
    files::{ABSENT_LISTING, EMPTY_LISTING, names_hash},
    js::sort_utf16,
    walk::{ViewRead, walk_hash},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::Path,
    sync::Arc,
    time::Duration,
};

pub(super) type Directory = Option<PathId>;
pub(super) type Views = BTreeMap<Directory, Option<Read>>;

#[derive(Clone, Eq, PartialEq)]
pub(super) struct Read {
    names: Option<String>,
    view: ViewRead,
    identity: Option<Stamp>,
    /// In a nested repository, or its own folder (032-880).
    nested: bool,
    /// The folders and links in it, where a tree goes on. None: it has none.
    inner: Option<Arc<Entries>>,
}

impl Read {
    /// The view had to be settled when read, not just now. Keep the file
    /// ledger's two-second margin as well as Stamp's coarse-clock guard.
    pub(super) fn holds(&self, stat: &rustix::fs::Stat, at: i64) -> bool {
        let Some(id) = self.identity else {
            return false;
        };
        let Ok(ms) = u64::try_from(at.saturating_sub(2_000)) else {
            return false;
        };
        !self.nested
            && self.listed()
            && self.view != ViewRead::Unknown
            && id == Stamp::new(stat)
            && id.proof(Duration::from_millis(ms)).is_some()
    }

    pub fn nested(&self) -> bool {
        self.nested
    }
    /// False for a link, an unreadable directory and a directory holding a
    /// name JS cannot represent.
    pub fn listed(&self) -> bool {
        self.names.is_some()
    }
    pub(super) fn names(&self) -> Option<&str> {
        self.names.as_deref()
    }
    pub fn absent(&self) -> bool {
        self.names.as_deref() == Some(ABSENT_LISTING)
    }
    pub(super) fn unlisted() -> Self {
        Self {
            names: None,
            view: ViewRead::Unknown,
            identity: None,
            nested: false,
            inner: None,
        }
    }
    /// For a name that leads to no folder: what is there, if anything.
    fn no_folder(entry: &Entry, nested: bool) -> Self {
        let kind = match entry {
            Entry::Missing => "-",
            Entry::File(..) => "f",
            _ => "o",
        };
        Self {
            names: Some(ABSENT_LISTING.into()),
            view: ViewRead::Hash(walk_hash(format!(r#"["{kind}"]"#).as_bytes())),
            identity: None,
            nested,
            inner: None,
        }
    }
    /// For a name outside each nested repository: would a read say this again?
    pub(super) fn still_none(&self, entry: &Entry) -> bool {
        matches!(entry, Entry::Missing | Entry::File(..) | Entry::Other)
            && *self == Self::no_folder(entry, false)
    }
    pub(super) fn inner(&self) -> Option<Arc<Entries>> {
        self.inner.clone()
    }
}

pub(super) fn directory(listing: &str) -> io::Result<&str> {
    if listing == "./" {
        return Ok("");
    }
    let name = listing
        .strip_suffix('/')
        .ok_or_else(|| io::Error::other("expected a listing path"))?;
    validate(name.as_bytes())?;
    Ok(name)
}

pub(super) fn listing(name: &str) -> String {
    if name.is_empty() {
        "./".into()
    } else {
        format!("{name}/")
    }
}

pub(super) fn bare(ledger: &Ledger, dir: Directory) -> io::Result<&str> {
    dir.map_or(Ok(""), |id| {
        str::from_utf8(ledger.paths().require(id)?).map_err(io::Error::other)
    })
}

/// Directories above an added or removed file. A recursive glob can gain
/// files under an existing empty directory the previous walk did not name.
pub(super) struct Affected(BTreeSet<Directory>);
impl Affected {
    pub fn by(ledger: &Ledger, revision: &Staged) -> io::Result<Self> {
        let mut dirs = BTreeSet::new();
        for change in revision.changes() {
            if change.old_hash.is_none() || change.new_hash.is_none() {
                dirs.insert(None);
                for ancestor in path(ledger.paths().require(change.path)?)
                    .ancestors()
                    .skip(1)
                {
                    if let Some(id) = ledger
                        .paths()
                        .lookup(ancestor.as_os_str().as_encoded_bytes())
                    {
                        dirs.insert(Some(id));
                    }
                }
            }
        }
        Ok(Self(dirs))
    }
    /// Only the folder of each file that somebody wrote.
    pub fn around(ledger: &Ledger, revision: &Staged) -> io::Result<Self> {
        let changed = revision.changes().iter().map(|c| c.path);
        let mut dirs = BTreeSet::new();
        for id in changed.chain(revision.touched().iter().copied()) {
            let dir = path(ledger.paths().require(id)?).parent().unwrap();
            dirs.extend((ledger.paths().lookup(dir.as_os_str().as_encoded_bytes())).map(Some));
        }
        Ok(Self(dirs))
    }
    pub fn contains(&self, dir: Directory) -> bool {
        self.0.contains(&dir)
    }
}

impl Listing {
    /// Register the listing path before observing it. No disk reads at key
    /// time. True until a pass has observed it.
    pub fn name(&mut self, ledger: &mut Ledger, listing: &str) -> io::Result<bool> {
        let name = directory(listing)?;
        let id = if name.is_empty() {
            None
        } else {
            Some(ledger.intern(name.as_bytes())?)
        };
        self.named.insert(id);
        if let std::collections::btree_map::Entry::Vacant(slot) = self.views.entry(id) {
            slot.insert(None);
            self.registration = std::sync::Arc::new(());
        }
        Ok(self.views[&id].is_none())
    }

    /// Whether a pass has observed it, by its name or in a followed tree. The
    /// names of the worktree itself are in every pass.
    pub(crate) fn looked_at(&self, ledger: &Ledger, listing: &str) -> bool {
        matches!(listing, "./" | "/")
            || self.followed(ledger, listing)
            || self.view_of(ledger, listing).is_some()
    }

    /// Check-key input. Unknown (including a raw name JS cannot represent)
    /// differs from the explicit absent and empty markers.
    pub fn hash(&self, ledger: &Ledger, listing: &str) -> Option<&str> {
        self.view_of(ledger, listing)?.names.as_deref()
    }

    /// `squeal_keys::walk::walk_view` input, never a live read.
    pub fn view(&self, ledger: &Ledger, listing: &str) -> ViewRead {
        self.view_of(ledger, listing)
            .map_or(ViewRead::Unknown, |r| r.view.clone())
    }

    /// How often `below` went over all files. Diagnostic only.
    pub fn searches(&self) -> u64 {
        self.searches.get()
    }

    /// Recursive glob: self plus every directory holding a ledger file.
    /// The argument is the bare directory, "" for the worktree root. A read
    /// at run time also reaches the others (`reached`).
    pub fn below(&self, ledger: &Ledger, dir: &str) -> io::Result<Vec<String>> {
        if ledger.head().is_none() {
            return Err(io::Error::new(
                io::ErrorKind::WouldBlock,
                "membership not reconciled yet",
            ));
        }
        if !dir.is_empty() {
            validate(dir.as_bytes())?;
        }
        self.searches.set(self.searches.get() + 1);
        let mut dirs = BTreeSet::from([dir]);
        // What is in a closed one is in no ledger (032-1321).
        let shut = self.rules.shut.iter();
        for shut in shut.filter_map(|name| str::from_utf8(name).ok()) {
            let ancestors = Path::new(shut.trim_end_matches('/')).ancestors();
            let inside = ancestors.take_while(|p| dir.is_empty() || p.starts_with(dir));
            dirs.extend(inside.filter_map(Path::to_str));
        }
        for id in ledger.present() {
            // Restored ignored rows may still be awaiting exact membership.
            if ledger.hash(id) == Content::Unknown {
                continue;
            }
            let rel = path(ledger.paths().require(id)?);
            for ancestor in rel.ancestors().skip(1).take_while(|p| p.starts_with(dir)) {
                let name = ancestor
                    .to_str()
                    .ok_or_else(|| io::Error::other("non-UTF-8 recursive listing path"))?;
                // A known directory was added with every directory above it.
                if !dirs.insert(name) {
                    break;
                }
            }
        }
        let mut paths: Vec<_> = dirs.into_iter().map(listing).collect();
        sort_utf16(&mut paths);
        Ok(paths)
    }
}

pub(super) type Entries = Vec<(Vec<u8>, FileType)>;
/// So often a folder that moves is read in one look.
const READS: usize = 3;

/// The view and the sorted entries behind it. An unreadable directory is one
/// that cannot be listed, not a reason to stop observing the worktree.
pub(super) fn look(root: &Root, name: &str) -> io::Result<(Read, Entries)> {
    match try_look(root, name) {
        Err(e) if root.moving && e.kind() == io::ErrorKind::WouldBlock => {
            Ok((Read::unlisted(), vec![]))
        }
        read => read,
    }
}

/// An error also if it moves and nobody needs a proof.
pub(super) fn try_look(root: &Root, name: &str) -> io::Result<(Read, Entries)> {
    // To read one folder again costs less than another look at everything.
    let moved = |read: &io::Result<_>| {
        (read.as_ref()).is_err_and(|e: &io::Error| e.kind() == io::ErrorKind::WouldBlock)
    };
    let mut read = observe(root, Path::new(name));
    for _ in 1..READS {
        if moved(&read) {
            read = observe(root, Path::new(name));
        }
    }
    match read {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => Ok((Read::unlisted(), vec![])),
        read => read.map_err(|e| io::Error::new(e.kind(), format!("list {name:?}: {e}"))),
    }
}

#[cfg(all(test, target_os = "linux"))]
thread_local!(pub(super) static OBSERVATIONS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });

fn observe(root: &Root, rel: &Path) -> io::Result<(Read, Entries)> {
    #[cfg(all(test, target_os = "linux"))]
    OBSERVATIONS.set(OBSERVATIONS.get() + 1);
    // Git does not describe a nested repository, but a listing needs no git.
    let mut entry = root.inspect(rel)?;
    let nested = matches!(entry, Entry::Outside);
    if nested {
        entry = root.inspect_nested(rel)?;
    }
    let dir = match entry {
        Entry::Directory(fd) => fd,
        Entry::Link(_) | Entry::Outside | Entry::Closed => {
            return Ok((Read::unlisted(), vec![]));
        }
        entry => {
            return Ok((Read::no_folder(&entry, nested), vec![]));
        }
    };
    let before = Stamp::of(&dir)?;
    let mut entries = Vec::new();
    for item in Dir::read_from(&dir)? {
        let item = item?;
        let name = item.file_name();
        if matches!(name.to_bytes(), b"." | b"..") {
            continue;
        }
        if entries.len() >= 2_000_000 {
            return Err(io::Error::other("directory entry limit"));
        }
        let kind = match item.file_type() {
            FileType::Unknown => {
                FileType::from_raw_mode(statat(&dir, name, AtFlags::SYMLINK_NOFOLLOW)?.st_mode)
            }
            kind => kind,
        };
        entries.push((name.to_bytes().to_vec(), kind));
    }
    // Reopen from the root as well: the original fd may be a moved directory.
    let again = match nested {
        true => root.inspect_nested(rel)?,
        false => root.inspect(rel)?,
    };
    let after = match again {
        Entry::Directory(fd) => Some(Stamp::of(&fd)?),
        _ => None,
    };
    if after.as_ref() != Some(&before) {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "directory changed during read",
        ));
    }
    entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
    let names = entries
        .iter()
        .map(|(name, _)| str::from_utf8(name))
        .collect::<Result<Vec<_>, _>>()
        .ok()
        .map(|names| {
            if names.is_empty() {
                EMPTY_LISTING.to_owned()
            } else {
                names_hash(&names)
            }
        });
    let leads = |kind| matches!(kind, FileType::Directory | FileType::Symlink);
    let inner: Entries = (entries.iter().filter(|(_, kind)| leads(*kind)).cloned()).collect();
    let read = Read {
        names,
        view: proof(&entries),
        identity: Some(before),
        nested,
        inner: (!inner.is_empty()).then(|| Arc::new(inner)),
    };
    Ok((read, entries))
}

/// The `listing-read.ts` JSON framing makes even delimiter bytes unambiguous.
pub(super) fn proof(entries: &[(Vec<u8>, FileType)]) -> ViewRead {
    let mut encoded = String::from(r#"["d",["#);
    for (i, (name, ty)) in entries.iter().enumerate() {
        let kind = match ty {
            FileType::Symlink => return ViewRead::Unknown,
            FileType::RegularFile => "f",
            FileType::Directory => "d",
            _ => "o",
        };
        if i != 0 {
            encoded.push(',');
        }
        encoded.push_str(&format!(r#"["{}","{kind}"]"#, hex(name)));
    }
    encoded.push_str("]]");
    ViewRead::Hash(walk_hash(encoded.as_bytes()))
}
