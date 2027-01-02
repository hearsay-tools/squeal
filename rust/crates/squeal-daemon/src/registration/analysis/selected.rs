//! Which test files a name selects: a test file, a source that they read, a folder.
use super::*;
use crate::{registration::projection, socket::Refusal};
use squeal_engine::assembly::{FileView, StatusView};
use std::collections::BTreeSet;

/// The test files that these names select: each of them that is one, and of the rest
/// what reads them.
pub(super) struct Selected<'a> {
    view: &'a StatusView<'a>,
    walks: &'a walks::Walks,
    names: &'a BTreeSet<String>,
    /// None: each name is a test file, and that question needs no list.
    entries: Option<walks::Entries>,
}

impl<'a> Selected<'a> {
    pub fn new(
        view: &'a StatusView<'a>,
        walks: &'a walks::Walks,
        names: &'a BTreeSet<String>,
    ) -> Self {
        let own: HashSet<_> = if names.is_empty() {
            HashSet::new()
        } else {
            view.files()
                .filter_map(|row| names.contains(row.path).then_some(row.path))
                .collect()
        };
        let wanted = |name: &str| names.contains(name) && !own.contains(name);
        let entries = (own.len() < names.len()).then(|| walks.entries(wanted));
        Self {
            view,
            walks,
            names,
            entries,
        }
    }

    /// An error: nobody knows at this key what the file reads.
    pub fn has(&self, f: &FileView<'_>) -> io::Result<bool> {
        let whole = |name: &String| self.view.starts_with(f.project, name);
        if self.names.contains(f.path) || self.names.iter().any(whole) {
            return Ok(true);
        }
        let Some(entries) = &self.entries else {
            return Ok(false);
        };
        let file = TestFileRef::new(f.project, f.path);
        let reads = self.walks.reads(&file, f.key, entries);
        reads.ok_or_else(|| io::ErrorKind::WouldBlock.into())
    }
}

/// More files than this are not told one by one (032-1396).
const MOST: usize = 500;

impl Analysis {
    /// Each test file that these names select, with its key and result: those of a
    /// checkpoint, and every one below a name that is a folder. None, if that is not
    /// known for one of them, or they are too many.
    pub(in crate::registration) fn named(
        &self,
        view: &StatusView<'_>,
        names: &[String],
    ) -> Option<Result<projection::Detail, Refusal>> {
        let names = names.iter().cloned().collect();
        let selected = Selected::new(view, &self.walks, &names);
        let below = |path: &str| {
            let mut folders = path.match_indices('/').map(|(at, _)| &path[..at]);
            folders.any(|folder| names.contains(folder))
        };
        let mut files = vec![];
        for f in view.files() {
            if below(f.path) || selected.has(&f).ok()? {
                files.push(f);
            }
            if files.len() > MOST {
                return None;
            }
        }
        Some(projection::told(view, files))
    }
}
