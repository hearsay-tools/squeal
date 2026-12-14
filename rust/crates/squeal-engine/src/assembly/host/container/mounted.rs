//! The image ID covers the image, not its worktree bind mount. The isolated
//! interpreter records those inputs alongside the payload's portable digest.
//! Compare through the pinned worktree, never by running a host interpreter.
use super::*;
use crate::install::DiskInstall;
use squeal_keys::{digest::sha256_hex, packages::InstallSource};
use std::time::Instant;

enum Input {
    File(Option<String>),
    Directory(Option<Vec<String>>),
    Link(String),
}

pub(in crate::assembly) struct Proof {
    pub hash: String,
    inputs: Vec<(String, Input)>,
}

impl Proof {
    pub fn parse(image: &Value) -> io::Result<Self> {
        let invalid = || io::Error::other("invalid in-image pytest proof");
        let hash = python::string(&image[1])?;
        if hash.len() != 64 {
            return Err(invalid());
        }
        let mut inputs = Vec::new();
        for row in image[2].as_array().ok_or_else(invalid)? {
            let [kind, path, value] = row.as_array().ok_or_else(invalid)?.as_slice() else {
                return Err(invalid());
            };
            let path = python::string(path)?;
            crate::paths::validate(path.as_bytes())?;
            let input = match kind.as_str() {
                Some("file") => Input::File(
                    (!value.is_null())
                        .then(|| python::string(value))
                        .transpose()?,
                ),
                Some("link") => Input::Link(python::string(value)?),
                Some("dir") if value.is_null() => Input::Directory(None),
                Some("dir") => Input::Directory(Some(
                    value
                        .as_array()
                        .ok_or_else(invalid)?
                        .iter()
                        .map(python::string)
                        .collect::<io::Result<_>>()?,
                )),
                _ => return Err(invalid()),
            };
            inputs.push((path, input));
        }
        Ok(Self { hash, inputs })
    }

    pub fn current(
        &self,
        tree: &WorktreeEnv,
        stop: &AtomicBool,
        deadline: Instant,
    ) -> io::Result<bool> {
        let disk = DiskInstall::new(tree.root())?;
        for (path, expected) in &self.inputs {
            if stop.load(Ordering::Acquire) || Instant::now() >= deadline {
                return Ok(false);
            }
            let same = match expected {
                Input::File(hash) => disk.read(path)?.map(|bytes| sha256_hex(&[&bytes])) == *hash,
                Input::Link(target) => disk.read_link(path)? == *target,
                Input::Directory(None) => !disk.is_directory(path)?,
                Input::Directory(Some(names)) => {
                    let mut actual: Vec<_> = disk
                        .entries(path)?
                        .into_iter()
                        .map(|(name, _)| name)
                        .filter(|n| n != "__pycache__")
                        .collect();
                    actual.sort_unstable();
                    actual == *names
                }
            };
            if !same {
                return Ok(false);
            }
        }
        disk.finish()?;
        Ok(true)
    }
}
