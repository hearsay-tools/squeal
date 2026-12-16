//! The flat-config worker can keep a directory lookup even when it didn't
//! find a config. Pin candidates to that instance, not to an individual call.
use super::*;
use squeal_keys::files::blob_hash;
use std::{collections::BTreeSet, path::Path};

const NAMES: [&str; 6] = [
    "eslint.config.js",
    "eslint.config.mjs",
    "eslint.config.cjs",
    "eslint.config.ts",
    "eslint.config.mts",
    "eslint.config.cts",
];

#[derive(Default)]
pub(super) struct Configs {
    // Empty only for standalone callers without a revision (root only).
    scope: BTreeSet<PathBuf>,
    pinned: BTreeMap<PathBuf, Vec<Option<String>>>,
}

impl Configs {
    fn read(root: &Path, format: ObjectFormat, dir: &Path) -> Result<Vec<Option<String>>, LintOff> {
        NAMES
            .iter()
            .map(|name| {
                let path = dir.join(name);
                Ok(source::optional(root, &path.to_string_lossy())?
                    .map(|bytes| blob_hash(&bytes, format)))
            })
            .collect()
    }

    pub fn standalone(&self) -> bool {
        self.scope.is_empty()
    }

    pub fn prepare(&mut self, files: &[(String, String)]) -> bool {
        self.scope = source::folders(files.iter().map(|(p, _)| p.as_str()))
            .into_iter()
            .map(Path::to_owned)
            .collect();
        self.scope.iter().any(|dir| !self.pinned.contains_key(dir))
    }

    /// Only a new ESLint instance can establish a new set of observations.
    /// A refresh that keeps the instance must check, not replace, its pins.
    pub fn pin(&mut self, root: &Path, format: ObjectFormat) -> Result<(), LintOff> {
        let mut pinned = BTreeMap::new();
        if self.standalone() {
            pinned.insert(PathBuf::new(), Self::read(root, format, Path::new(""))?);
        }
        for dir in &self.scope {
            pinned.insert(dir.clone(), Self::read(root, format, dir)?);
        }
        self.pinned = pinned;
        Ok(())
    }

    pub fn verify(&self, root: &Path, format: ObjectFormat, paths: &[&str]) -> Result<(), LintOff> {
        // typedTsconfigs can have consulted any folder, not only this part's.
        for dir in source::folders(paths.iter().copied())
            .into_iter()
            .chain(self.scope.iter().map(PathBuf::as_path))
        {
            if !self.pinned.contains_key(dir) {
                return Err(source::unavailable(&dir.to_string_lossy()));
            }
        }
        for (dir, expected) in &self.pinned {
            Self::compare(dir, expected, &Self::read(root, format, dir)?)?;
        }
        Ok(())
    }

    fn compare(
        dir: &Path,
        expected: &[Option<String>],
        found: &[Option<String>],
    ) -> Result<(), LintOff> {
        if let Some(i) = expected.iter().zip(found).position(|(a, b)| a != b) {
            return Err(source::unavailable(&dir.join(NAMES[i]).to_string_lossy()));
        }
        Ok(())
    }
}
