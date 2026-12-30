use super::relative;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// Supplied by listing reconciliation. All paths are root-relative OS names.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct WatchSpec {
    pub excluded: BTreeSet<PathBuf>,
    pub extra_files: BTreeSet<PathBuf>,
    /// Per-file watches for aliases of hard-linked files, with observed inode.
    pub hard_links: BTreeMap<PathBuf, u64>,
}

/// Intern each retained policy name once per subscription. The same id can
/// represent an exclusion, an exact override, and an inode watch.
#[derive(Default, PartialEq, Eq)]
pub(super) struct Rules {
    names: BTreeMap<PathBuf, u32>,
    flags: Vec<Flags>,
}

#[derive(Default, PartialEq, Eq)]
struct Flags {
    excluded: bool,
    extra: bool,
    has_extra: bool,
    inode: Option<u64>,
}

impl Rules {
    pub fn new(spec: WatchSpec) -> io::Result<Self> {
        let mut rules = Self::default();
        for path in spec.excluded {
            rules.entry(path)?.excluded = true;
        }
        for path in spec.extra_files {
            rules.expect(&path)?;
        }
        for (path, inode) in spec.hard_links {
            rules.entry(path)?.inode = Some(inode);
        }
        Ok(rules)
    }

    /// One more exact input.
    pub fn expect(&mut self, path: &Path) -> io::Result<()> {
        for parent in path
            .ancestors()
            .skip(1)
            .take_while(|p| !p.as_os_str().is_empty())
        {
            self.entry(parent.to_owned())?.has_extra = true;
        }
        self.entry(path.to_owned())?.extra = true;
        Ok(())
    }

    fn entry(&mut self, path: PathBuf) -> io::Result<&mut Flags> {
        if !relative(&path) {
            return Err(io::Error::other(format!(
                "invalid watch path: {}",
                path.display()
            )));
        }
        let next = u32::try_from(self.flags.len()).map_err(io::Error::other)?;
        let id = self.names.entry(path).or_insert_with(|| {
            self.flags.push(Flags::default());
            next
        });
        Ok(&mut self.flags[*id as usize])
    }

    fn get(&self, path: &Path) -> Option<&Flags> {
        self.names.get(path).map(|id| &self.flags[*id as usize])
    }

    pub fn includes(&self, path: &Path) -> bool {
        !path.iter().any(|name| name == ".git")
            && (self.get(path).is_some_and(|f| f.extra)
                || !path
                    .ancestors()
                    .any(|p| self.get(p).is_some_and(|f| f.excluded)))
    }

    pub fn extra_below(&self, path: &Path) -> bool {
        self.get(path).is_some_and(|f| f.has_extra) && !path.iter().any(|p| p == ".git")
    }

    /// The exact inputs below a folder of packages. Only there does the watch
    /// go behind a link (032-603).
    #[cfg(target_os = "linux")]
    pub fn packages<'a>(&'a self, dir: &'a Path) -> impl Iterator<Item = &'a Path> {
        let modules = dir.iter().any(|name| name == "node_modules");
        self.names
            .iter()
            .filter(move |(path, id)| {
                modules && self.flags[**id as usize].extra && path.starts_with(dir)
            })
            .map(|(path, _)| path.as_path())
    }

    pub fn extra(&self, path: &Path) -> bool {
        self.get(path).is_some_and(|f| f.extra)
    }

    pub fn links(&self) -> impl Iterator<Item = (&Path, u64)> {
        self.names.iter().filter_map(|(path, id)| {
            let inode = self.flags[*id as usize].inode?;
            self.includes(path).then_some((path.as_path(), inode))
        })
    }
}
