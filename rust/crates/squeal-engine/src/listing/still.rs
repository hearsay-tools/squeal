//! 032-566. Which directories nothing was added to or removed from since a run
//! was launched. A directory's times and inode change with its names, also when
//! a name comes and goes again, which no later look at the names can tell.
use super::{
    inspect::{Entry, Root},
    path,
};
use rustix::fs::{Stat, fstat};
use std::{
    collections::{HashMap, HashSet},
    io,
    os::fd::AsFd,
    path::{Path, PathBuf},
};

#[derive(Default)]
pub(crate) struct Still {
    root: PathBuf,
    dirs: HashMap<PathBuf, Stamp>,
}

/// What to ask about, as paths below the root.
#[derive(Default)]
pub(crate) struct Names<'a> {
    pub files: Vec<&'a [u8]>,
    pub absent: Vec<&'a [u8]>,
    pub folders: Vec<&'a [u8]>,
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

    /// Did all of this stand like it does now ever since the launch: each of
    /// the `files` in the same folder, no file or folder at the `absent` names,
    /// and the same names in the `folders`, or no such folder? What is in a
    /// file its own times must say.
    pub fn holds(&self, added: Names) -> io::Result<bool> {
        let root = Root::open(&self.root)?;
        let mut found = HashSet::from([PathBuf::new()]);
        let mut whole = HashSet::new();
        for name in added.absent {
            let Some(dir) = missing(&root, path(name), &mut found)? else {
                return Ok(false);
            };
            whole.insert(dir);
        }
        for name in added.folders {
            // Missing or not, what is there now must have been there.
            let dir = path(name);
            let dir = missing(&root, dir, &mut found)?.unwrap_or(dir.to_owned());
            whole.insert(dir);
        }
        let mut above: HashSet<_> = added
            .files
            .iter()
            .filter_map(|file| path(file).parent().map(Path::to_owned))
            .collect();
        // Look at the directories last. If one is as it was, so were its names.
        let mut looks = HashMap::new();
        for dir in &whole {
            if !self.same(&root, dir, &mut looks)? {
                return Ok(false);
            }
        }
        // Another folder may have stood in the place of this one for a while.
        // Neither the files in it nor their times know. It was moved away and
        // back, so its times changed and those of the one above it.
        above.extend(whole);
        let dirs: HashSet<_> = above.iter().flat_map(|dir| dir.ancestors()).collect();
        for dir in dirs {
            let Some(parent) = dir.parent() else { continue };
            if !self.same(&root, parent, &mut looks)? && !self.same(&root, dir, &mut looks)? {
                return Ok(false);
            }
        }
        root.verify(&self.root)?;
        Ok(true)
    }

    fn same(
        &self,
        root: &Root,
        dir: &Path,
        looks: &mut HashMap<PathBuf, bool>,
    ) -> io::Result<bool> {
        if let Some(&same) = looks.get(dir) {
            return Ok(same);
        }
        let same = match (self.dirs.get(dir), root.inspect(dir)?) {
            (Some(before), Entry::Directory(fd)) => Stamp::of(&fstat(fd)?) == *before,
            _ => false,
        };
        looks.insert(dir.to_owned(), same);
        Ok(same)
    }
}

/// The directory this name is missing in, if it is. `found` are known ones.
fn missing(root: &Root, name: &Path, found: &mut HashSet<PathBuf>) -> io::Result<Option<PathBuf>> {
    let mut dir = PathBuf::new();
    for part in name {
        let next = dir.join(part);
        if !found.contains(&next) {
            match root.inspect(&next)? {
                Entry::Directory(_) => found.insert(next.clone()),
                Entry::Missing => return Ok(Some(dir)),
                _ => return Ok(None),
            };
        }
        dir = next;
    }
    Ok(None)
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
            // The disk's clock ticks every few ms. See "A run that read more".
            std::thread::sleep(std::time::Duration::from_millis(20));
            still
        }
    }
    impl Drop for Tree {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    fn absent(still: &Still, names: &[&[u8]]) -> io::Result<bool> {
        still.holds(Names {
            absent: names.to_vec(),
            ..Names::default()
        })
    }

    #[test]
    fn a_folder_kept_its_names_only_if_it_is_as_it_was() {
        let t = Tree::new("folders");
        let still = t.still();
        let same = |names: &[&[u8]]| {
            let folders = names.to_vec();
            still
                .holds(Names {
                    folders,
                    ..Names::default()
                })
                .unwrap()
        };
        assert!(same(&[b"", b"dir", b"dir/none"]));
        fs::write(t.0.join("dir/f"), "1").unwrap();
        assert!(!same(&[b"dir"]));
        assert!(same(&[b""]), "it still has the same names");
        assert!(!same(&[b"dir/f"]), "a file is no folder");
        fs::remove_dir_all(t.0.join("dir")).unwrap();
        assert!(!same(&[b"dir"]));
    }

    #[test]
    fn a_name_was_absent_only_if_its_directory_is_as_it_was() {
        let t = Tree::new("names");
        let still = t.still();
        assert!(absent(&still, &[b"dir/f", b"f", b"no/such/f"]).unwrap());
        assert!(!absent(&still, &[b"dir"]).unwrap(), "it is there");
        // A file that came and went. Only `dir` says so.
        fs::write(t.0.join("dir/f"), "").unwrap();
        fs::remove_file(t.0.join("dir/f")).unwrap();
        assert!(!absent(&still, &[b"dir/f"]).unwrap());
        assert!(!absent(&still, &[b"f", b"dir/other"]).unwrap());
        assert!(absent(&still, &[b"f"]).unwrap());
        // Nobody looked at a directory that was made since.
        fs::create_dir(t.0.join("dir/new")).unwrap();
        assert!(!absent(&still, &[b"dir/new/f"]).unwrap());
    }

    #[test]
    fn a_file_stood_there_only_if_no_folder_above_it_was_moved() {
        let t = Tree::new("above");
        fs::write(t.0.join("dir/f"), "").unwrap();
        let stood = |still: &Still| {
            let files = vec![&b"dir/f"[..]];
            let names = Names {
                files,
                ..Names::default()
            };
            still.holds(names).unwrap()
        };
        // New names beside it, or beside its folder, do not move the folder.
        for beside in ["dir/g", "g"] {
            let still = t.still();
            fs::write(t.0.join(beside), "").unwrap();
            assert!(stood(&still), "{beside}");
        }
        let still = t.still();
        fs::rename(t.0.join("dir"), t.0.join("aside")).unwrap();
        fs::rename(t.0.join("aside"), t.0.join("dir")).unwrap();
        assert!(!stood(&still));
    }

    #[test]
    fn what_a_link_or_a_nested_checkout_hides_is_not_absent() {
        let t = Tree::new("links");
        fs::create_dir_all(t.0.join("dir/nested/.git")).unwrap();
        symlink("dir", t.0.join("link")).unwrap();
        let still = t.still();
        assert!(!absent(&still, &[b"link/f"]).unwrap());
        assert!(!absent(&still, &[b"dir/nested/f"]).unwrap());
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
        assert!(!absent(&still, &[b"dir/f"]).unwrap());
    }
}
