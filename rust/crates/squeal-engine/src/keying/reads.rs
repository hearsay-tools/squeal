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

pub(super) fn build(
    ledger: &mut Ledger,
    listing: &Listing,
    plan: Plan<'_>,
    live: std::sync::Weak<()>,
) -> io::Result<Index> {
    let mut index = Index::new(live, ledger.epoch(), plan.policy.rules);
    let mut checked = BTreeSet::new();
    for (name, project_plan) in plan.projects {
        let inputs = Inputs { ledger, listing };
        let source = DiskInstall::new(listing.root())?;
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
            producer,
            runner,
            files,
            locks,
        } = project_plan;
        let (installed, note, patches, mut keys) =
            if let Some(hash) = &producer.identity.native_install {
                (hash.clone(), None, "none".into(), None)
            } else {
                let deps = installed_dependencies(&source, host.root.as_deref().unwrap_or(""))?;
                (
                    deps.fingerprint.clone(),
                    deps.note.clone(),
                    deps.patches.clone(),
                    Some(deps.dependency_keys(host.packages.as_ref())),
                )
            };
        let core = producer.identity.core(
            keys.as_ref().map_or(&installed, |k| &k.environment),
            producer.variables(&plan.policy.allowlist)?,
        );
        let environment = environment_record(
            &core,
            &runner,
            |p| inputs.hash(p).ok(),
            producer.ci(),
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
            installed,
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
            let dependencies = keys
                .as_mut()
                .map(|k| k.of(file.closure.packages.as_ref()))
                .unwrap_or_default();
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
