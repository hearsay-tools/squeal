//! One bounded git snapshot per drain. Only disk work is scoped to hints:
//! listing without pathspecs also finds descendants and preserves raw names.
use super::path;
use crate::{
    paths::validate,
    revision::{HeadState, Ledger},
};
use squeal_keys::files::ObjectFormat;
use squeal_wire::tree::Tree;
use squeal_worktree::WorktreeEnv;
use std::{collections::BTreeSet, ffi::OsString, io, path::PathBuf, time::Duration};

pub(super) struct Repository {
    pub root: PathBuf,
    git: PathBuf,
    temp: PathBuf,
    env: Vec<(OsString, OsString)>,
    timeout: Duration,
    pub deadline: Option<std::time::Instant>,
    pub format: ObjectFormat,
}

impl Repository {
    pub fn new(env: &WorktreeEnv, timeout: Duration) -> io::Result<Self> {
        let vars: Vec<_> = env.vars().clone().into_iter().collect();
        let format = Tree {
            root: env.root(),
            git: env.git(),
            temp_dir: env.temp(),
            env: &vars,
            timeout,
        }
        .object_format()?;
        Ok(Self {
            root: env.root().into(),
            git: env.git().into(),
            temp: env.temp().into(),
            env: vars,
            timeout,
            deadline: None,
            format,
        })
    }

    pub fn tree(&self) -> io::Result<Tree<'_>> {
        // Never let git silently move up to an enclosing checkout.
        self.root.join(".git").symlink_metadata()?;
        Ok(Tree {
            root: &self.root,
            git: &self.git,
            env: &self.env,
            temp_dir: &self.temp,
            timeout: self.deadline.map_or(self.timeout, |d| {
                self.timeout
                    .min(d.saturating_duration_since(std::time::Instant::now()))
            }),
        })
    }
}

pub(super) struct Status {
    pub head: Option<String>,
    pub excluded: BTreeSet<PathBuf>,
    dirty: bool,
    unmerged: Vec<Vec<u8>>,
}

pub fn records(raw: &[u8]) -> io::Result<impl Iterator<Item = &[u8]>> {
    if !raw.is_empty() && !raw.ends_with(&[0]) {
        return Err(invalid());
    }
    Ok(raw.split(|&b| b == 0).filter(|x| !x.is_empty()))
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid git worktree response")
}

impl super::Listing {
    pub(crate) fn dirty_matches(&self, code: impl Fn(&[u8]) -> bool) -> io::Result<bool> {
        let raw = self.repo.tree()?.raw_status()?;
        Ok(records(&raw)?.any(|entry| match entry {
            [b'?', b' ', name @ ..] => code(name),
            [b'1', b' ', ..] => entry.splitn(9, |&b| b == b' ').nth(8).is_some_and(&code),
            _ => false,
        }))
    }
}
impl Status {
    pub fn read(tree: &Tree<'_>) -> io::Result<Self> {
        let raw = tree.raw_status()?;
        let mut oid = None;
        let mut excluded = BTreeSet::new();
        let mut dirty = false;
        let mut unmerged = vec![];
        for entry in records(&raw)? {
            match entry {
                [b'#', b' ', ..] => {
                    if let Some(head) = entry.strip_prefix(b"# branch.oid ") {
                        oid = Some(match head {
                            b"(initial)" => None,
                            hex if matches!(hex.len(), 40 | 64)
                                && hex.iter().all(u8::is_ascii_hexdigit) =>
                            {
                                Some(str::from_utf8(hex).unwrap().to_owned())
                            }
                            _ => return Err(invalid()),
                        });
                    }
                }
                [b'!', b' ', name @ ..] | [b'?', b' ', name @ ..]
                    if entry[0] == b'!' || name.ends_with(b"/") =>
                {
                    let name = name.strip_suffix(b"/").unwrap_or(name);
                    validate(name)?;
                    excluded.insert(path(name).to_owned());
                }
                [b'u', b' ', ..] => {
                    let name = entry
                        .splitn(11, |&b| b == b' ')
                        .nth(10)
                        .ok_or_else(invalid)?;
                    validate(name)?;
                    unmerged.push(name.to_vec());
                    dirty = true;
                }
                [b'1' | b'?', b' ', ..] => dirty = true,
                _ => return Err(invalid()),
            }
        }
        Ok(Self {
            head: oid.ok_or_else(invalid)?,
            excluded,
            dirty,
            unmerged,
        })
    }
    pub fn into_head(self, ledger: &mut Ledger) -> io::Result<HeadState> {
        let conflicts = self
            .unmerged
            .iter()
            .map(|name| ledger.intern(name))
            .collect::<io::Result<_>>()?;
        Ok(HeadState {
            head: self.head,
            dirty: self.dirty,
            unmerged: Some(conflicts),
        })
    }
}

pub(super) fn mark_ignored(
    tree: &Tree<'_>,
    ledger: &Ledger,
    input: &[u8],
    candidates: &mut [crate::revision::Candidate],
) -> io::Result<()> {
    if input.is_empty() {
        return Ok(());
    }
    let raw = tree.raw_ignored(input)?;
    let mut ignored = BTreeSet::new();
    for name in records(&raw)? {
        let path = name.strip_prefix(b"./").ok_or_else(invalid)?;
        ignored.insert(ledger.paths().lookup(path).ok_or_else(invalid)?);
    }
    for candidate in candidates {
        candidate.ignored |= ignored.contains(&candidate.path);
    }
    Ok(())
}
