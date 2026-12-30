//! The flat-config worker can keep a directory lookup even when it didn't
//! find a config. Pin candidates to that instance, not to an individual call.
use super::*;
use squeal_keys::files::blob_hash;
use std::{collections::BTreeSet, path::Path};

pub const CONFIG_NAMES: [&str; 6] = [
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
    typed_snapshot: bool,
    pinned: BTreeMap<PathBuf, Vec<Option<String>>>,
}

impl Configs {
    fn read(root: &Path, format: ObjectFormat, dir: &Path) -> Result<Vec<Option<String>>, LintOff> {
        CONFIG_NAMES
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
        for dir in source::folders(paths.iter().copied()) {
            let expected = self
                .pinned
                .get(dir)
                .ok_or_else(|| source::unavailable(&dir.to_string_lossy()))?;
            Self::compare(dir, expected, &Self::read(root, format, dir)?)?;
        }
        Ok(())
    }

    pub fn verify_snapshot(
        &mut self,
        root: &Path,
        format: ObjectFormat,
        fresh: bool,
        env: Option<&LintEnvironment>,
    ) -> Result<(), LintOff> {
        // A failed load doesn't tell us which folders it consulted.
        let Some(env) = env else {
            self.typed_snapshot = false;
            return self.verify_all(root, format);
        };
        // A nested config can first import TypeScript in inputs or lint.
        // Only a *snapshot* with it runs session.ts's `relevant ??=` walk.
        let typed = env
            .packages
            .iter()
            .any(|p| Path::new(p).ends_with("typescript"));
        if fresh || (typed && !self.typed_snapshot) {
            self.verify_all(root, format)?;
        } else {
            self.verify(root, format, &[])?;
        }
        self.typed_snapshot = typed;
        Ok(())
    }

    /// A snapshot can consult any folder through typedTsconfigs, including
    /// folders outside the current part or left over from an earlier revision.
    fn verify_all(&self, root: &Path, format: ObjectFormat) -> Result<(), LintOff> {
        for dir in &self.scope {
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
            return Err(source::unavailable(
                &dir.join(CONFIG_NAMES[i]).to_string_lossy(),
            ));
        }
        Ok(())
    }
}
