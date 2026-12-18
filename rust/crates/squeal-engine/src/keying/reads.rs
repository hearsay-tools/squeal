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
    packages::{InstallSource, installed_dependencies},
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
        if !matches!(self.ledger.hash(self.id(&test.path)?), Content::Present(_)) {
            return Err(invalid(format!("missing test {test:?}")));
        }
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

mod build;
pub(super) use build::build;
