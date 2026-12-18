//! Read the acknowledged ledger and views. Disk reads here are additional
//! evidence, never a substitute for an unobserved file or directory.
use super::{
    FileKey, Index, ProjectKey, directory,
    index::ClosurePath,
    invalid,
    plan::{File, Plan, Project},
};
use crate::{
    install::DiskInstall,
    listing::Listing,
    paths::PathId,
    revision::{Content, Ledger},
};
use squeal_keys::{
    check_key::{TestFile, encode_segment, key_from_segments, runtime_identity},
    environment::{KEY_FORMAT_VERSION, environment_record},
    files::{GitEntry, git_entry_hash},
    js::sort_utf16,
    packages::{InstallSource, RunnerPackages, installed_dependencies},
    walk::{ViewRead, walk_view},
};
mod imports;
mod memo;
pub(super) use memo::Memo;
use std::{
    collections::{BTreeSet, HashMap},
    io,
};

struct Inputs<'a> {
    ledger: &'a Ledger,
    listing: &'a Listing,
}
impl Inputs<'_> {
    fn id(&self, p: &str) -> io::Result<PathId> {
        self.ledger
            .paths()
            .lookup(p.as_bytes())
            .ok_or_else(|| invalid(format!("missing path id for {p}")))
    }
    fn walk_path(&self, p: &str) -> io::Result<ClosurePath> {
        if p.ends_with('/') {
            Ok(ClosurePath::Listing(directory(self.ledger, p)?))
        } else if p == ".git" {
            Ok(ClosurePath::Git)
        } else {
            self.id(p).map(ClosurePath::File)
        }
    }
    fn hash(&self, p: &str) -> io::Result<Option<String>> {
        if p.ends_with('/') {
            return self
                .listing
                .hash(self.ledger, p)
                .map(|h| Some(h.into()))
                .ok_or_else(|| invalid(format!("unknown listing {p}")));
        }
        if p == ".git" {
            let meta = self.listing.root().join(p).symlink_metadata()?;
            return Ok(git_entry_hash(Some(if meta.is_dir() {
                GitEntry::Directory
            } else {
                GitEntry::File
            })));
        }
        match self.ledger.hash(self.id(p)?) {
            Content::Present(h) => Ok(Some(h.into())),
            Content::Absent => Ok(None),
            Content::Unknown => Err(invalid(format!("unobserved input {p}"))),
        }
    }
    fn view(&self, name: &str) -> ViewRead {
        if name.ends_with('/') {
            return self.listing.view(self.ledger, name);
        }
        match self.hash(name) {
            Ok(Some(h)) => ViewRead::Hash(h),
            Ok(None) => ViewRead::Absent,
            Err(_) => ViewRead::Unknown,
        }
    }
    fn verify_runtime(&self, source: &DiskInstall, name: &str) -> io::Result<bool> {
        if self.hash(name)?.is_some() {
            self.verify(source, name)?;
            Ok(true)
        } else if source.modified(name)?.is_some() {
            Err(invalid(format!("unsupported runtime entry {name}")))
        } else {
            Ok(false)
        }
    }
    fn file(
        &self,
        source: &DiskInstall,
        file: File<'_>,
        project: &ProjectKey,
        shared: &[PathId],
        dependencies: String,
        imports: Option<Vec<super::Imports>>,
    ) -> io::Result<FileKey> {
        let test = &file.closure.test_file;
        let mut inputs = BTreeSet::from_iter(shared.iter().copied());
        let mut segments = vec![];
        let mut closure = Vec::with_capacity(file.paths.len());
        let mut listings = vec![];
        for (name, hash) in &project.environment.descriptor.files {
            if name.ends_with('/') {
                listings.push((
                    directory(self.ledger, name)?,
                    hash.clone()
                        .ok_or_else(|| invalid("missing environment listing"))?,
                ));
            }
        }
        for name in &file.paths {
            let hash = self.hash(name)?;
            segments.push(encode_segment(name, hash.as_deref()));
            let entry = self.walk_path(name)?;
            match entry {
                ClosurePath::Listing(dir) => listings.push((dir, hash.unwrap())),
                ClosurePath::File(id) => {
                    inputs.insert(id);
                }
                ClosurePath::Git => (),
            }
            closure.push(entry);
        }
        let mut paths = file.runtime.keys().cloned().collect::<Vec<_>>();
        sort_utf16(&mut paths);
        let mut missing = vec![];
        let mut unmade = vec![];
        for name in &paths {
            let id = self.id(name)?;
            inputs.insert(id);
            if self.verify_runtime(source, name)? {
                continue;
            }
            if file.runtime[name] {
                unmade.push(id);
            } else {
                missing.push(name.clone());
            }
        }
        let runtime = runtime_identity(&paths, &missing);
        let env = &project.environment.hash;
        let key = key_from_segments(
            env,
            TestFile {
                project: &test.project,
                path: &test.path,
            },
            &segments,
            &dependencies,
            &runtime,
        );
        let view = walk_view(env, &project.installed, &file.paths, |name| self.view(name));

        Ok(FileKey {
            closure: closure.into_boxed_slice(),
            key,
            inputs: inputs.into_iter().collect(),
            dependencies,
            runtime,
            listings,
            imports,
            view,
            globs: file.closure.globs.is_some(),
            unmade,
            declared: file
                .declared
                .iter()
                .map(|p| self.id(p))
                .collect::<io::Result<_>>()?,
            excluded: paths
                .iter()
                .map(|p| self.id(p))
                .collect::<io::Result<_>>()?,
            created: paths
                .iter()
                .filter(|p| file.runtime[*p])
                .map(|p| self.id(p))
                .collect::<io::Result<_>>()?,
        })
    }
}

// Project files are appended together, in keying order. Keep that order for
// the lazy graph, but share identical consecutive runtime lookups. Manifest
// lookups can depend on which runtime closures the graph has already seen.
pub(super) struct InstallReplay {
    root: String,
    environment: RunnerPackages,
    runs: Vec<(std::ops::Range<usize>, RunnerPackages)>,
}

fn copy_packages(packages: &RunnerPackages) -> RunnerPackages {
    RunnerPackages {
        imports: packages.imports.clone(),
        builtins: packages.builtins.clone(),
        runner: packages.runner.clone(),
    }
}

fn same_runtime(a: &RunnerPackages, b: &RunnerPackages) -> bool {
    a.builtins == b.builtins
        && a.runner.is_empty()
        && b.runner.is_empty()
        && a.imports.len() == b.imports.len()
        && a.imports
            .iter()
            .zip(&b.imports)
            .all(|(x, y)| !x.manifest && !y.manifest && x.from == y.from && x.name == y.name)
}

impl InstallReplay {
    fn capture(
        host: &squeal_wire::runner::Environment,
        files: &[File<'_>],
        start: usize,
    ) -> Option<Self> {
        let mut replay = Self {
            root: host.root.clone().unwrap_or_default(),
            environment: copy_packages(host.packages.as_ref()?),
            runs: Vec::new(),
        };
        for (slot, file) in (start..).zip(files) {
            replay.record(slot, file.closure.packages.as_ref()?);
        }
        Some(replay)
    }

    fn record(&mut self, slot: usize, packages: &RunnerPackages) {
        if let Some((range, previous)) = self.runs.last_mut()
            && same_runtime(previous, packages)
        {
            range.end += 1;
        } else {
            self.runs.push((slot..slot + 1, copy_packages(packages)));
        }
    }
}

impl Index {
    /// A matching lock alone proves neither pnpm graph selection nor npm
    /// package transparency. Replay just the installed inputs of `build`.
    pub(crate) fn installs_match(&self, root: &std::path::Path) -> io::Result<bool> {
        let mut checked = 0;
        for (name, project) in &self.projects {
            let Some(replay) = &project.replay else {
                return Ok(false);
            };
            let source = DiskInstall::new(root)?;
            let deps = installed_dependencies(&source, &replay.root)?;
            let proven = deps.note.is_none() && project.note.is_none();
            let mut keys = deps.dependency_keys(Some(&replay.environment));
            let matches = proven
                && keys.installed == project.installed
                && keys.environment == project.environment.descriptor.installed_dependencies
                && replay.runs.iter().all(|(range, packages)| {
                    let segment = keys.of(Some(packages));
                    checked += range.len();
                    self.rows().get(range.clone()).is_some_and(|rows| {
                        rows.iter()
                            .all(|((owner, _), file)| owner == name && file.dependencies == segment)
                    })
                });
            // A failed lazy read can produce the same opaque fallback as a
            // successful scan. Consume the source only after the last `of`.
            drop(keys);
            source.finish()?;
            if !matches {
                return Ok(false);
            }
        }
        Ok(checked == self.rows().len())
    }
}

mod build;
pub(super) use build::build;

#[cfg(test)]
mod differential;
