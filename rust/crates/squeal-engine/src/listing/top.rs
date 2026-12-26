//! 032-910. What a test finds when it lists the worktree itself. The names
//! that git ignores are left out: tools and tests make and remove such entries
//! there all the time. So is `.git`, which every worktree has. A glob of a
//! module is not read here but as any folder (`views.rs`): the runner loads an
//! ignored file too.
use super::{Hints, Listing, git, inspect::Root, path, views::proof};
use rustix::fs::{AtFlags, Dir, FileType, statat};
use squeal_keys::{
    files::{EMPTY_LISTING, names_hash},
    walk::ViewRead,
};
use squeal_watch::Watch;
use std::{
    collections::BTreeSet,
    ffi::OsStr,
    io,
    os::unix::{ffi::OsStrExt, fs::MetadataExt},
    path::Path,
    sync::Arc,
};

type Names = BTreeSet<Vec<u8>>;

/// The names as one look found them, and which look last found them moved.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Stamp {
    /// None before the first look, or with a name that JS cannot represent.
    pub names: Option<Arc<str>>,
    pub moved: u64,
}

pub(super) struct Top {
    pub stamp: Stamp,
    pub view: ViewRead,
    names: Names,
    /// Of `names`, those that git has said it does not ignore. It has no
    /// other word for an empty folder or a pipe.
    asked: Names,
    times: [i64; 4],
}

impl Default for Top {
    fn default() -> Self {
        Self {
            stamp: Stamp::default(),
            view: ViewRead::Unknown,
            names: Names::new(),
            asked: Names::new(),
            times: [0; 4],
        }
    }
}

fn first(path: &Path) -> Option<Vec<u8>> {
    let name = path.components().next()?;
    Some(name.as_os_str().as_bytes().to_vec())
}

impl Listing {
    pub(super) fn look_top(
        &self,
        root: &Root,
        members: &git::Membership,
        ignored: &Names,
        hints: &Hints,
        watch: &mut Watch,
    ) -> io::Result<Top> {
        let old = &self.top;
        let member = |name: &[u8]| members.tops.contains(name);
        // Git also calls a folder ignored that holds a tracked file.
        let ignored = |name: &[u8]| ignored.contains(name) && !member(name);
        let meta = std::fs::File::from(root.fd.try_clone()?).metadata()?;
        let times = [
            meta.mtime(),
            meta.mtime_nsec(),
            meta.ctime(),
            meta.ctime_nsec(),
        ];
        // An entry that stands throughout is in every read, also of a folder
        // that moves meanwhile. What comes or goes is for the next look.
        let mut entries = vec![];
        for item in Dir::read_from(&root.fd)? {
            let item = item?;
            let name = item.file_name();
            let bytes = name.to_bytes();
            if matches!(bytes, b"." | b".." | b".git") || ignored(bytes) {
                continue;
            }
            let kind = match item.file_type() {
                FileType::Unknown => match statat(&root.fd, name, AtFlags::SYMLINK_NOFOLLOW) {
                    Ok(stat) => FileType::from_raw_mode(stat.st_mode),
                    Err(_) => continue,
                },
                kind => kind,
            };
            entries.push((bytes.to_vec(), kind));
        }
        let there: Names = entries.iter().map(|(name, _)| name.clone()).collect();
        let mut asked: Names = (there.iter())
            .filter(|n| !member(n) && !old.asked.contains(*n))
            .cloned()
            .collect();
        // What came and went between two looks is in no read. The watcher says
        // its name, as the times of the folder say that there was one.
        let mut gone = Names::new();
        if old.stamp.moved != 0 && times != old.times {
            let hinted = hints.paths.iter().filter_map(|p| first(p));
            gone = (hinted.chain(watch.waiting().filter_map(first)))
                .filter(|n| n != b".git" && !there.contains(n) && !old.names.contains(n))
                .filter(|n| !ignored(n) && !member(n))
                .collect();
            asked.extend(gone.iter().cloned());
        }
        let ignored = self.ignored_tops(&asked)?;
        entries.retain(|(name, _)| !ignored.contains(name));
        entries.sort_unstable_by(|a, b| a.0.cmp(&b.0));
        entries.dedup_by(|a, b| a.0 == b.0);
        let names: Names = entries.iter().map(|(name, _)| name.clone()).collect();
        let view = proof(&entries);
        let moved = names != old.names
            || view != old.view
            || old.stamp.moved == 0
            || hints.lost.is_some()
            || gone.iter().any(|n| !ignored.contains(n));
        Ok(Top {
            stamp: Stamp {
                names: digest(&names),
                moved: old.stamp.moved + u64::from(moved),
            },
            view,
            asked: names.iter().filter(|n| !member(n)).cloned().collect(),
            names,
            times,
        })
    }

    /// Ask for each name also as a folder: what is gone has no kind.
    fn ignored_tops(&self, names: &Names) -> io::Result<Names> {
        if names.is_empty() {
            return Ok(Names::new());
        }
        let mut input = vec![];
        for name in names {
            for end in [&b"\0"[..], b"/\0"] {
                input.extend_from_slice(b"./");
                input.extend_from_slice(name);
                input.extend_from_slice(end);
            }
        }
        let raw = self.repo.tree()?.raw_ignored(&input)?;
        let name = |found: &[u8]| {
            let name = found.strip_prefix(b"./").unwrap_or(found);
            name.strip_suffix(b"/").unwrap_or(name).to_vec()
        };
        Ok(git::records(&raw)?.map(name).collect())
    }

    /// The names now. They are of the last look, accepted or not, so ask only
    /// for a key that is made, or a run that is judged, right after one.
    pub fn top(&self) -> &Stamp {
        &self.top.stamp
    }

    pub(crate) fn top_view(&self) -> ViewRead {
        self.top.view.clone()
    }

    /// From now on a test needs these names: a look that finds them moved
    /// says so, as of any folder.
    pub(crate) fn name_top(&mut self) {
        self.topped.get_or_insert(self.top.stamp.moved);
    }

    pub(super) fn top_moved(&self, top: &Top) -> bool {
        self.topped.is_some_and(|told| told != top.stamp.moved)
    }
}

fn digest(names: &Names) -> Option<Arc<str>> {
    let names = names.iter().map(|n| OsStr::from_bytes(n).to_str());
    let names: Vec<_> = names.collect::<Option<_>>()?;
    Some(if names.is_empty() {
        EMPTY_LISTING.into()
    } else {
        names_hash(&names).into()
    })
}

/// The part of a name that stands in the worktree itself.
pub(super) fn part(name: &[u8]) -> Vec<u8> {
    first(path(name)).unwrap_or_default()
}
