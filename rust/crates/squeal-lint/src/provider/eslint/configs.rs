//! The flat-config worker can keep a directory lookup even when it didn't
//! find a config. Pin candidates to that instance, not to an individual call.
use super::*;
use squeal_keys::files::blob_hash;
use std::{collections::HashMap, path::Path};

const NAMES: [&str; 6] = [
    "eslint.config.js",
    "eslint.config.mjs",
    "eslint.config.cjs",
    "eslint.config.ts",
    "eslint.config.mts",
    "eslint.config.cts",
];

#[derive(Default)]
pub(super) struct Configs(HashMap<PathBuf, Vec<Option<String>>>);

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

    pub fn prepare(
        &mut self,
        root: &Path,
        format: ObjectFormat,
        paths: &[&str],
    ) -> Result<(), LintOff> {
        for dir in source::folders(paths.iter().copied()) {
            let found = Self::read(root, format, dir)?;
            if let Some(expected) = self.0.get(dir) {
                Self::compare(dir, expected, &found)?;
            } else {
                self.0.insert(dir.into(), found);
            }
        }
        Ok(())
    }

    pub fn verify(&self, root: &Path, format: ObjectFormat, paths: &[&str]) -> Result<(), LintOff> {
        for dir in source::folders(paths.iter().copied()) {
            let expected = self
                .0
                .get(dir)
                .ok_or_else(|| source::unavailable(&dir.to_string_lossy()))?;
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
