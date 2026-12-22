//! Listing paths are not file paths. Keep only the directory id (None for
//! root) and the two different digests: key names and raw name/kind proof.
use super::{
    Listing, Pass,
    inspect::{Entry, Root},
    path,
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
    fs::File,
    io,
    os::unix::fs::MetadataExt,
    path::Path,
};

type Directory = Option<PathId>;
pub(super) type Views = BTreeMap<Directory, Option<Read>>;

#[derive(Eq, PartialEq)]
pub(super) struct Read {
    names: Option<String>,
    view: ViewRead,
    identity: Option<Identity>,
}

fn directory(listing: &str) -> io::Result<&str> {
    if listing == "./" {
        return Ok("");
    }
    let name = listing
        .strip_suffix('/')
        .ok_or_else(|| io::Error::other("expected a listing path"))?;
    validate(name.as_bytes())?;
    Ok(name)
}

fn listing(name: &str) -> String {
    if name.is_empty() {
        "./".into()
    } else {
        format!("{name}/")
    }
}

/// The bare directories of `Listing::below`, also the ones a recursive read
/// must find in a key before its result can be saved.
pub(crate) fn below<'a>(ledger: &'a Ledger, dir: &'a str) -> io::Result<BTreeSet<&'a str>> {
    if ledger.head().is_none() {
        return Err(io::Error::new(
            io::ErrorKind::WouldBlock,
            "membership not reconciled yet",
        ));
    }
    if !dir.is_empty() {
        validate(dir.as_bytes())?;
    }
    let mut dirs = BTreeSet::from([dir]);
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
    Ok(dirs)
}

impl Pass {
    /// Registered listing paths to invalidate, even on a view-only pass.
    pub fn moved(&self) -> &[String] {
        &self.moved
    }
}

impl Listing {
    /// Register the listing path before observing it. No disk reads at key time.
    pub fn name(&mut self, ledger: &mut Ledger, listing: &str) -> io::Result<()> {
        let name = directory(listing)?;
        let id = if name.is_empty() {
            None
        } else {
            Some(ledger.intern(name.as_bytes())?)
        };
        if let std::collections::btree_map::Entry::Vacant(slot) = self.views.entry(id) {
            slot.insert(None);
            self.registration = std::sync::Arc::new(());
        }
        Ok(())
    }

    fn read(&self, ledger: &Ledger, listing: &str) -> Option<&Read> {
        let name = directory(listing).ok()?;
        let id = if name.is_empty() {
            None
        } else {
            Some(ledger.paths().lookup(name.as_bytes())?)
        };
        self.views.get(&id)?.as_ref()
    }

    /// Check-key input. Unknown (including a raw name JS cannot represent)
    /// differs from the explicit absent and empty markers.
    pub fn hash(&self, ledger: &Ledger, listing: &str) -> Option<&str> {
        self.read(ledger, listing)?.names.as_deref()
    }

    /// `squeal_keys::walk::walk_view` input, never a live read.
    pub fn view(&self, ledger: &Ledger, listing: &str) -> ViewRead {
        self.read(ledger, listing)
            .map_or(ViewRead::Unknown, |r| r.view.clone())
    }

    /// Recursive glob: self plus every directory holding a ledger file.
    /// The argument is the bare directory, "" for the worktree root.
    pub fn below(&self, ledger: &Ledger, dir: &str) -> io::Result<Vec<String>> {
        let mut paths: Vec<_> = below(ledger, dir)?.into_iter().map(listing).collect();
        sort_utf16(&mut paths);
        Ok(paths)
    }

    pub(super) fn observe_views(
        &self,
        root: &Root,
        ledger: &Ledger,
        revision: &Staged,
    ) -> io::Result<(Views, Vec<String>)> {
        let mut affected = BTreeSet::new();
        // A recursive glob can gain files under an existing empty directory
        // that was not itself named by the previous walk.
        for change in revision.changes() {
            if change.old_hash.is_none() || change.new_hash.is_none() {
                affected.insert(None);
                for ancestor in path(ledger.paths().require(change.path)?)
                    .ancestors()
                    .skip(1)
                {
                    if let Some(id) = ledger
                        .paths()
                        .lookup(ancestor.as_os_str().as_encoded_bytes())
                    {
                        affected.insert(Some(id));
                    }
                }
            }
        }
        let mut moved = Vec::new();
        let mut views = Views::new();
        for (&id, old) in &self.views {
            let name = match id {
                Some(id) => {
                    str::from_utf8(ledger.paths().require(id)?).map_err(io::Error::other)?
                }
                None => "",
            };
            let next = observe(root, Path::new(name))
                .map_err(|e| io::Error::new(e.kind(), format!("list {name:?}: {e}")))?;
            if old.as_ref() != Some(&next) || affected.contains(&id) {
                moved.push(listing(name));
            }
            views.insert(id, Some(next));
        }
        sort_utf16(&mut moved);
        Ok((views, moved))
    }
}

#[derive(PartialEq, Eq)]
struct Identity {
    dev: u64,
    ino: u64,
    mtime: (i64, i64),
    ctime: (i64, i64),
}
fn identity(dir: &File) -> io::Result<Identity> {
    let m = dir.metadata()?;
    Ok(Identity {
        dev: m.dev(),
        ino: m.ino(),
        mtime: (m.mtime(), m.mtime_nsec()),
        ctime: (m.ctime(), m.ctime_nsec()),
    })
}

fn observe(root: &Root, rel: &Path) -> io::Result<Read> {
    let dir = match root.inspect(rel)? {
        Entry::Directory(fd) => File::from(fd),
        Entry::Link(_) | Entry::Outside => {
            return Ok(Read {
                names: None,
                view: ViewRead::Unknown,
                identity: None,
            });
        }
        entry => {
            let kind = match entry {
                Entry::Missing => "-",
                Entry::File(..) => "f",
                _ => "o",
            };
            return Ok(Read {
                names: Some(ABSENT_LISTING.into()),
                view: ViewRead::Hash(walk_hash(format!(r#"["{kind}"]"#).as_bytes())),
                identity: None,
            });
        }
    };
    let before = identity(&dir)?;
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
    let after = match root.inspect(rel)? {
        Entry::Directory(fd) => Some(identity(&File::from(fd))?),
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
    Ok(Read {
        names,
        view: proof(&entries),
        identity: Some(before),
    })
}

/// The `listing-read.ts` JSON framing makes even delimiter bytes unambiguous.
fn proof(entries: &[(Vec<u8>, FileType)]) -> ViewRead {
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
