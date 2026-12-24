//! 032-611: packages that the install copied or hard-linked from a folder
//! (`file:`, an injected workspace package). The lockfile names only that
//! folder, so what is in them is read from the installed files.
use super::{EntryKind, Install};
use crate::digest::{sha256_hex, sha256_text};
use crate::js::compare_utf16;
use squeal_json::{array, to_string};
use std::collections::BTreeMap;
use std::io;

/// The digest of each such package, by its lockfile's name for it.
#[derive(Default, Clone)]
pub(super) struct Copied(BTreeMap<String, String>);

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

/// What a package folder holds. Every source must give the same digest for
/// the same files, on every machine.
#[derive(Default)]
pub struct FolderFiles(Vec<(String, &'static str, String)>);

impl FolderFiles {
    pub fn file(&mut self, path: String, bytes: &[u8]) {
        self.0.push((path, "file", sha256_hex(&[bytes])));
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
            // Its packages are entries of the lockfile themselves.
            if name == "node_modules" {
                continue;
            }
            let path = super::under(&dir, &name);
            let full = super::under(top, &path);
            match kind {
                EntryKind::Directory => stack.push(path),
                EntryKind::Link => files.link(path, read_link(&full)?),
                EntryKind::File => {
                    files.file(path, &read(&full)?.ok_or(io::ErrorKind::WouldBlock)?);
                }
                EntryKind::Other => (),
            }
        }
    }
    Ok(files.digest())
}
