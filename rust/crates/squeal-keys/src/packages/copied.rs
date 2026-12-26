//! 032-611: packages that the install copied or hard-linked from a folder
//! (`file:`, an injected workspace package). The lockfile names only that
//! folder, so what is in them is read from the installed files.
use super::{EntryKind, Install, linked::Place};
use crate::digest::{hex, sha256_text};
use crate::js::compare_utf16;
use sha2::{Digest, Sha256};
use squeal_json::{array, to_string};
use std::collections::BTreeMap;
use std::io;

/// The digest of each such package, by its lockfile's name for it, and the
/// place of those that are links out of the worktree.
#[derive(Default, Clone)]
pub(super) struct Copied(BTreeMap<String, String>, BTreeMap<String, Place>);

impl Copied {
    pub fn add(&mut self, install: &Install, id: &str, folder: &str) -> io::Result<()> {
        let digest = match install.source.folder(&install.path(folder)) {
            // The readers of the lockfile name a missing folder.
            Err(e) if absent(&e) => "absent".into(),
            digest => digest?,
        };
        // pnpm's flat layout can hold one package at several places.
        self.0.entry(id.to_owned()).or_default().push_str(&digest);
        Ok(())
    }

    /// A package that is a link out of the worktree.
    pub fn set(&mut self, id: &str, digest: String, place: Place) {
        self.0.insert(id.to_owned(), digest);
        self.1.insert(id.to_owned(), place);
    }

    pub fn places(self) -> BTreeMap<String, Place> {
        self.1
    }

    /// A marker of a workspace package, with the folder it links to.
    pub fn marked(&self, marker: &str) -> String {
        (self.0.get(marker)).map_or_else(|| marker.into(), |files| format!("{marker}#{files}"))
    }

    pub fn get(&self, id: &str) -> Option<&String> {
        self.0.get(id)
    }

    /// Nothing for an install without them: its keys stay as they were.
    pub fn text(&self) -> String {
        (self.0.iter())
            .map(|(id, digest)| format!("\0copied\0{id}\0{digest}"))
            .collect()
    }
}

fn absent(e: &io::Error) -> bool {
    use io::ErrorKind::{NotADirectory, NotFound};
    matches!(e.kind(), NotFound | NotADirectory)
}

/// What a package folder holds, without `node_modules` and `.git`. Every
/// source must give the same digest for the same files, on every machine.
#[derive(Default)]
pub struct FolderFiles(Vec<(String, &'static str, String)>);

impl FolderFiles {
    /// The length that it read. A linked folder can hold large files.
    pub fn file(&mut self, path: String, mut content: impl io::Read) -> io::Result<u64> {
        let (mut hash, mut length) = (Sha256::new(), 0);
        let mut block = vec![0; 1 << 16];
        loop {
            let read = match content.read(&mut block) {
                Ok(0) => break,
                Ok(n) => n,
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            };
            hash.update(&block[..read]);
            length += read as u64;
        }
        self.0.push((path, "file", hex(&hash.finalize())));
        Ok(length)
    }

    /// A file with the reason why its content is left out, for example that no
    /// test that this user runs can read it either.
    pub fn unread(&mut self, path: String, why: &'static str) {
        self.0.push((path, why, String::new()));
    }

    pub fn link(&mut self, path: String, target: String) {
        self.0.push((path, "link", target));
    }

    pub fn digest(mut self) -> String {
        self.0.sort_by(|a, b| compare_utf16(&a.0, &b.0));
        let rows: Vec<_> = (self.0.into_iter())
            .map(|(path, kind, value)| array![path, kind, value])
            .collect();
        sha256_text(&to_string(&array!["squeal-package-files/1", rows]))
    }
}

pub(super) fn read_folder(
    top: &str,
    entries: impl Fn(&str) -> io::Result<Vec<(String, EntryKind)>>,
    read: impl Fn(&str) -> io::Result<Option<Vec<u8>>>,
    read_link: impl Fn(&str) -> io::Result<String>,
) -> io::Result<String> {
    let mut files = FolderFiles::default();
    let mut stack = vec![String::new()];
    while let Some(dir) = stack.pop() {
        for (name, kind) in entries(&super::under(top, &dir))? {
            // Its packages are entries of the lockfile themselves. A folder
            // that is linked can be a repository (032-613).
            if matches!(&*name, "node_modules" | ".git") {
                continue;
            }
            let path = super::under(&dir, &name);
            let full = super::under(top, &path);
            match kind {
                EntryKind::Directory => stack.push(path),
                EntryKind::Link => files.link(path, read_link(&full)?),
                EntryKind::File => {
                    let bytes = read(&full)?.ok_or(io::ErrorKind::WouldBlock)?;
                    files.file(path, &*bytes)?;
                }
                EntryKind::Other => (),
            }
        }
    }
    Ok(files.digest())
}
