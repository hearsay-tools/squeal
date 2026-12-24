//! 032-566. Which directories nothing was added to or removed from since a run
//! was launched. A directory's times and inode change with its names, also when
//! a name comes and goes again, which no later look at the names can tell.
use super::{
    inspect::{Entry, Root},
    path,
};
use rustix::fs::{Stat, fstat};
use std::{
    collections::HashMap,
    io,
    os::fd::AsFd,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(crate) struct Still {
    root: PathBuf,
    dirs: HashMap<PathBuf, Stamp>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) struct Stamp {
    id: (u64, u64),
    modified: (i64, i64),
    changed: (i64, i64),
}

impl Stamp {
    pub(super) fn of(stat: &Stat) -> Self {
        // The types of these differ by platform.
        #[allow(clippy::unnecessary_cast)]
        Self {
            id: (stat.st_dev as u64, stat.st_ino as u64),
            modified: (stat.st_mtime as i64, stat.st_mtime_nsec as i64),
            changed: (stat.st_ctime as i64, stat.st_ctime_nsec as i64),
        }
    }

    /// Whole seconds: two changes within one would look like none.
    fn coarse(&self) -> bool {
        self.modified.1 == 0 && self.changed.1 == 0
    }
}

impl Still {
    pub(super) fn new(root: &Path) -> Self {
        Self {
            root: root.to_owned(),
            dirs: HashMap::new(),
        }
    }

    /// Before the names of the directory are read.
    pub(super) fn note(&mut self, rel: &Path, dir: impl AsFd) -> io::Result<()> {
        let stamp = Stamp::of(&fstat(dir)?);
        if !stamp.coarse() {
            self.dirs.insert(rel.to_owned(), stamp);
        }
        Ok(())
    }

    /// Nothing had any of these names, from the launch until now.
    pub fn absent(&self, names: &[&[u8]]) -> io::Result<bool> {
        let root = Root::open(&self.root)?;
        for name in names {
            if !self.missing(&root, path(name))? {
                return Ok(false);
            }
        }
        root.verify(&self.root)?;
        Ok(true)
    }

    fn missing(&self, root: &Root, name: &Path) -> io::Result<bool> {
        let mut dir = PathBuf::new();
        for part in name {
            let next = dir.join(part);
            match root.inspect(&next)? {
                Entry::Directory(_) => dir = next,
                // Look at the directory last. If it is as it was, so was this.
                Entry::Missing => return self.same(root, &dir),
                _ => return Ok(false),
            }
        }
        Ok(false)
    }

    fn same(&self, root: &Root, dir: &Path) -> io::Result<bool> {
        let Some(before) = self.dirs.get(dir) else {
            return Ok(false);
        };
        Ok(match root.inspect(dir)? {
            Entry::Directory(fd) => Stamp::of(&fstat(fd)?) == *before,
            _ => false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink, time::UNIX_EPOCH};

    struct Tree(PathBuf);
    impl Tree {
        fn new(name: &str) -> Self {
            let name = format!("still-{name}-{}", std::process::id());
            let root = Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../target")
                .join(name);
            fs::create_dir_all(root.join("dir")).unwrap();
            Self(root)
        }
        fn still(&self) -> Still {
            let mut still = Still::new(&self.0);
            for rel in ["", "dir"] {
                let dir = fs::File::open(self.0.join(rel)).unwrap();
                still.note(Path::new(rel), dir).unwrap();
            }
            still
        }
    }
    impl Drop for Tree {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[test]
    fn a_name_was_absent_only_if_its_directory_is_as_it_was() {
        let t = Tree::new("names");
        let still = t.still();
        assert!(still.absent(&[b"dir/f", b"f", b"no/such/f"]).unwrap());
        assert!(!still.absent(&[b"dir"]).unwrap(), "it is there");
        // A file that came and went. Only `dir` says so.
        fs::write(t.0.join("dir/f"), "").unwrap();
        fs::remove_file(t.0.join("dir/f")).unwrap();
        assert!(!still.absent(&[b"dir/f"]).unwrap());
        assert!(!still.absent(&[b"f", b"dir/other"]).unwrap());
        assert!(still.absent(&[b"f"]).unwrap());
        // Nobody looked at a directory that was made since.
        fs::create_dir(t.0.join("dir/new")).unwrap();
        assert!(!still.absent(&[b"dir/new/f"]).unwrap());
    }

    #[test]
    fn what_a_link_or_a_nested_checkout_hides_is_not_absent() {
        let t = Tree::new("links");
        fs::create_dir_all(t.0.join("dir/nested/.git")).unwrap();
        symlink("dir", t.0.join("link")).unwrap();
        let still = t.still();
        assert!(!still.absent(&[b"link/f"]).unwrap());
        assert!(!still.absent(&[b"dir/nested/f"]).unwrap());
    }

    #[test]
    fn times_in_whole_seconds_prove_nothing() {
        let whole = Stamp {
            id: (1, 2),
            modified: (3, 0),
            changed: (3, 0),
        };
        assert!(whole.coarse());
        let fine = Stamp {
            changed: (3, 1),
            ..whole
        };
        assert!(!fine.coarse());
        // Changed back by hand, its other time still tells.
        let t = Tree::new("times");
        let still = t.still();
        fs::write(t.0.join("dir/f"), "").unwrap();
        fs::remove_file(t.0.join("dir/f")).unwrap();
        let dir = fs::File::open(t.0.join("dir")).unwrap();
        dir.set_modified(UNIX_EPOCH).unwrap();
        assert!(!still.absent(&[b"dir/f"]).unwrap());
    }
}
