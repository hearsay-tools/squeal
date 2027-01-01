use super::relative;
use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

/// Supplied by listing reconciliation. All paths are root-relative OS names.
#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct WatchSpec {
    pub excluded: BTreeSet<PathBuf>,
    pub extra_files: BTreeSet<PathBuf>,
    /// The folders of `extra_files` whose names are an input too. Of the others
    /// only that they are there.
    pub listed: BTreeSet<PathBuf>,
    /// Per-file watches for aliases of hard-linked files, with observed inode.
    pub hard_links: BTreeMap<PathBuf, u64>,
}

/// Intern each retained policy name once per subscription. The same id can
/// represent an exclusion, an exact override, and an inode watch.
#[derive(Default)]
pub(super) struct Rules {
    names: BTreeMap<PathBuf, u32>,
    flags: Vec<Flags>,
}
/// The same names with the same flags. The ids differ by the order in which the
/// names came.
impl PartialEq for Rules {
    fn eq(&self, other: &Self) -> bool {
        let flags = |rules: &Self, id: &u32| rules.flags[*id as usize];
        self.names.len() == other.names.len()
            && (self.names.iter().zip(&other.names))
                .all(|((a, i), (b, j))| a == b && flags(self, i) == flags(other, j))
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Flags {
    excluded: bool,
    extra: bool,
    listed: bool,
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
        for path in spec.listed {
            rules.entry(path)?.listed = true;
        }
        for (path, inode) in spec.hard_links {
            rules.entry(path)?.inode = Some(inode);
        }
        Ok(rules)
    }

    /// The exact inputs that `next` has beside these, if nothing else is new
    /// there and nothing is gone (032-1312). None: another watch is needed.
    pub fn more(&self, next: &Self) -> Option<Vec<PathBuf>> {
        let mut old = self.names.iter().peekable();
        let mut more = vec![];
        for (path, id) in &next.names {
            let now = next.flags[*id as usize];
            let before = old.next_if(|(name, _)| *name == path);
            let before = before.map_or(Flags::default(), |(_, id)| self.flags[*id as usize]);
            let gone = before.extra && !now.extra || before.has_extra && !now.has_extra;
            if gone || before.excluded != now.excluded || before.inode != now.inode {
                return None;
            }
            if now.extra && !before.extra {
                // A file with links has a watch of its own, if the rules let it in.
                if now.inode.is_some() {
                    return None;
                }
                more.push(path.clone());
            }
        }
        old.next().is_none().then_some(more)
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

    /// This very name is left out, not only one above it.
    pub fn excludes(&self, path: &Path) -> bool {
        self.get(path).is_some_and(|f| f.excluded)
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

    /// What comes and goes in this folder is news by its name alone.
    pub fn listed(&self, path: &Path) -> bool {
        self.get(path).is_some_and(|f| f.listed)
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

#[test]
fn a_name_that_comes_later_makes_the_same_rules_as_one_from_the_start() {
    let rules = |names: &[&str]| {
        Rules::new(WatchSpec {
            excluded: [PathBuf::from("made")].into(),
            extra_files: names.iter().map(PathBuf::from).collect(),
            ..WatchSpec::default()
        })
        .unwrap()
    };
    let mut later = rules(&["z/one"]);
    assert!(later != rules(&["a/deep/none", "z/one"]));
    later.expect(Path::new("a/deep/none")).unwrap();
    assert!(later == rules(&["a/deep/none", "z/one"]));
    assert!(later.extra_below(Path::new("a")) && later.extra(Path::new("a/deep/none")));
    assert!(later != rules(&["a/deep", "z/one"]));
    assert!(later.expect(Path::new("../out")).is_err());
}
