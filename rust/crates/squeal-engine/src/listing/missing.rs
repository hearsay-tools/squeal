//! 032-1202: one missing parent can answer for many exact inputs in this
//! comparison. It is not evidence for the next one, even on a quiet watch.
use super::{Content, Entry, HashSet, Ledger, Listing, Path, PathId, Root, inspect, io};
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Parents {
    gone: HashSet<PathBuf>,
    // Last such prefix, with its slash. Names from one test often come together.
    recent: Vec<u8>,
}

impl Parents {
    pub fn below(
        &mut self,
        walk: &mut inspect::Walk,
        root: &Root,
        name: &Path,
    ) -> io::Result<bool> {
        if !self.recent.is_empty()
            && name
                .as_os_str()
                .as_encoded_bytes()
                .starts_with(&self.recent)
        {
            return Ok(true);
        }
        let Some((Entry::Missing, prefix)) = walk.boundary(root, name.parent().unwrap())? else {
            return Ok(false);
        };
        self.recent.clear();
        self.recent
            .extend_from_slice(prefix.as_os_str().as_encoded_bytes());
        self.recent.push(b'/');
        self.gone.insert(prefix);
        Ok(true)
    }

    /// Second independent look after Git instead of a ledger stat of each
    /// name below. Even a link or a new boundary calls for a retry.
    pub fn confirm(self, walk: &mut inspect::Walk, root: &Root) -> io::Result<()> {
        for dir in self.gone {
            if !matches!(walk.boundary(root, &dir)?, Some((Entry::Missing, _))) {
                return Err(inspect::moved());
            }
        }
        walk.spill();
        Ok(())
    }
}

impl Listing {
    // 032-1202: never shortcut a first look, restored name, or a name whose
    // absence can still change a rule (e.g. a folder where a file was read).
    pub(super) fn plain_absence(&self, ledger: &Ledger, id: PathId) -> bool {
        let rules = &self.rules;
        ledger.hash(id) == Content::Absent
            && !rules.held.contains(&id)
            && !rules.standing.contains(&id)
            && !rules.nested.contains(&id)
            && !rules.outside.contains(&id)
            && !rules.closed.contains(&id)
            && !rules.leading.contains(&id)
            && !rules.unlisted_links.contains(&id)
            && !rules.links.contains_key(&id)
            && !rules.executable.contains(&id)
    }
}

#[test]
fn a_parent_returning_between_looks_refuses_the_pass() -> io::Result<()> {
    use std::{fs, os::unix::fs::symlink};
    let tmp = std::env::temp_dir()
        .canonicalize()?
        .join(format!("squeal-return-{}", std::process::id()));
    fs::create_dir(&tmp)?;
    let root = Root::open(&tmp)?;
    for link in [false, true] {
        let mut walk = inspect::Walk::default();
        let mut missing = Parents::default();
        assert!(missing.below(&mut walk, &root, Path::new("gone/pkg/one"))?);
        assert!(missing.below(&mut walk, &root, Path::new("gone/other/two"))?);
        assert_eq!(missing.gone.len(), 1);
        walk.spill();
        if link {
            symlink("elsewhere", tmp.join("gone"))?;
        } else {
            fs::create_dir(tmp.join("gone"))?;
        }
        assert_eq!(
            missing.confirm(&mut walk, &root).unwrap_err().kind(),
            io::ErrorKind::WouldBlock
        );
        if !link {
            fs::remove_dir(tmp.join("gone"))?;
        }
    }
    fs::remove_dir_all(tmp)
}
