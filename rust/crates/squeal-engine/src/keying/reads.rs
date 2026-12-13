//! Read the acknowledged ledger and views. Disk reads here are additional
//! evidence, never a substitute for an unobserved file or directory.
use super::{
    FileKey, Imports, Index, Observation, ProjectKey, directory,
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
    digest::sha1_hex,
    environment::{KEY_FORMAT_VERSION, environment_record},
    files::{GitEntry, ObjectFormat, blob_hash, git_entry_hash},
    js::sort_utf16,
    packages::{InstallSource, installed_dependencies},
    walk::{ViewRead, walk_view},
};
use squeal_wire::runner::FileImports;
use std::{
    collections::{BTreeSet, HashMap},
    io,
    path::Path,
};

struct Inputs<'a> {
    ledger: &'a Ledger,
    listing: &'a Listing,
    root: &'a Path,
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
            let meta = self.root.join(p).symlink_metadata()?;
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
    fn verify(&self, source: &DiskInstall, name: &str) -> io::Result<String> {
        let stale = || invalid(format!("unverified bytes for {name}"));
        let hash = self.hash(name)?.ok_or_else(stale)?;
        let bytes = source.read(name)?.ok_or_else(stale)?;
        let format = if hash.len() == 40 {
            ObjectFormat::Sha1
        } else {
            ObjectFormat::Sha256
        };
        if blob_hash(&bytes, format) != hash {
            return Err(stale());
        }
        Ok(sha1_hex(&[&bytes]))
    }
    fn imports(
        &self,
        source: &DiskInstall,
        imports: &Option<Vec<FileImports>>,
        hashes: &mut HashMap<PathId, String>,
    ) -> io::Result<Option<Vec<Imports>>> {
        let Some(imports) = imports else {
            return Ok(None);
        };
        let mut verified = vec![];
        for row in imports {
            let id = self.id(&row.path)?;
            if let std::collections::hash_map::Entry::Vacant(slot) = hashes.entry(id) {
                slot.insert(self.verify(source, &row.path)?);
            }
            if hashes[&id] != row.sha1 {
                return Err(invalid(format!("stale import graph for {}", row.path)));
            }
            let ids = |names: &[String]| {
                names
                    .iter()
                    .map(|p| self.id(p))
                    .collect::<io::Result<Vec<_>>>()
            };
            verified.push(Imports {
                path: id,
                static_paths: ids(&row.static_paths)?,
                dynamic: ids(&row.dynamic)?,
            });
        }
        Ok(Some(verified))
    }
    fn file(
        &self,
        source: &DiskInstall,
        file: File<'_>,
        project: &ProjectKey,
        shared: &[PathId],
        dependencies: String,
        hashes: &mut HashMap<PathId, String>,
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
            if self.hash(name)?.is_some() {
                self.verify(source, name)?;
            } else if source.modified(name)?.is_some() {
                return Err(invalid(format!("unsupported runtime entry {name}")));
            } else if file.runtime[name] {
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
        let imports = self.imports(source, &file.closure.imports, hashes)?;
        Ok(FileKey {
            closure: closure.into_boxed_slice(),
            key,
            inputs: inputs.into_iter().collect(),
            dependencies,
            runtime,
            listings,
            imports,
            view,
            unmade,
        })
    }
}

pub(super) fn build(
    ledger: &mut Ledger,
    listing: &Listing,
    read: &Observation<'_>,
    plan: Plan<'_>,
    live: std::sync::Weak<()>,
) -> io::Result<Index> {
    let mut index = Index::new(live, ledger.epoch(), plan.policy.rules);
    let mut checked = BTreeSet::new();
    for (name, project_plan) in plan.projects {
        let inputs = Inputs {
            ledger,
            listing,
            root: read.env.root(),
        };
        let source = DiskInstall::new(inputs.root)?;
        // 52 drops old members at scope boundaries. That is not proof of
        // absence for a path still named by a closure. Check once per id.
        for p in project_plan
            .inputs()
            .filter(|p| *p != ".git" && !p.ends_with('/'))
        {
            let id = inputs.id(p)?;
            if ledger.hash(id) == Content::Absent
                && checked.insert(id)
                && source.modified(p)?.is_some()
                && !source.is_directory(p)?
            {
                return Err(invalid(format!("unproved absence of {p}")));
            }
        }
        let Project {
            source: host,
            runner,
            files,
            locks,
        } = project_plan;
        let deps = installed_dependencies(&source, host.root.as_deref().unwrap_or(""))?;
        let note = deps.note.clone();
        let patches = deps.patches.clone();
        let mut keys = deps.dependency_keys(host.packages.as_ref());
        let core = read
            .identity
            .core(&keys.environment, plan.policy.env.clone());
        let environment = environment_record(
            &core,
            &runner,
            |p| inputs.hash(p).ok(),
            plan.policy.ci,
            KEY_FORMAT_VERSION,
        )
        .map_err(io::Error::other)?;
        let mut hashes = HashMap::new();
        let imports = inputs.imports(&source, &host.imports, &mut hashes)?;
        let roots = host
            .roots
            .as_ref()
            .map(|names| {
                names
                    .iter()
                    .map(|s| inputs.id(s))
                    .collect::<io::Result<_>>()
            })
            .transpose()?;
        let walk_files = runner
            .files
            .iter()
            .map(|p| inputs.walk_path(p))
            .collect::<io::Result<Box<_>>>()?;
        let mut project = ProjectKey {
            walk_files: Some(walk_files),
            patch_components: BTreeSet::new(),
            patch_subtrees: BTreeSet::new(),
            patch_inodes: BTreeSet::new(),
            patch_unbounded: false,
            environment,
            installed: keys.installed.clone(),
            note,
            patches,
            imports,
            roots,
        };
        let shared = runner
            .files
            .iter()
            .chain(&locks)
            .filter(|p| p.as_str() != ".git" && !p.ends_with('/'))
            .map(|p| inputs.id(p))
            .collect::<io::Result<Vec<_>>>()?;
        for file in files {
            let id = inputs.id(&file.closure.test_file.path)?;
            let dependencies = keys.of(file.closure.packages.as_ref());
            let entry = inputs.file(&source, file, &project, &shared, dependencies, &mut hashes)?;
            index.add((name.clone(), id), entry)?;
        }
        // Q2: lazy scans can suppress disk failures and still return a digest.
        // Nothing escapes this attempt before every source passes finish().
        drop(keys);
        let paths = source.finish_patches()?;
        let mut intern = |p: std::path::PathBuf| ledger.intern(p.as_os_str().as_encoded_bytes());
        project.patch_components = paths
            .components
            .into_iter()
            .map(&mut intern)
            .collect::<io::Result<_>>()?;
        project.patch_inodes = paths.inodes;
        project.patch_unbounded = paths.unbounded;
        project.patch_subtrees = paths
            .subtrees
            .into_iter()
            .map(intern)
            .collect::<io::Result<_>>()?;
        index.projects.insert(name, project);
    }
    Ok(index)
}
