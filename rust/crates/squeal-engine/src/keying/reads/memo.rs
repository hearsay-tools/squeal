//! Cache only the pure part. Every attempt still validates absence, installs,
//! runtime reads and import bytes, the bytes by the times of the file (`sums`). Never share the live-index capability.
use super::*;
use crate::keying::{Imports, Pack};
use squeal_store::repos::TestFileRef;

#[derive(Default)]
pub(in crate::keying) struct Memo {
    #[cfg(test)]
    pub(in crate::keying) hits: usize,
    projects: HashMap<String, Common>,
    files: HashMap<TestFileRef, Saved>,
    pub(super) graphs: Graphs,
    pub(super) sums: Sums,
}

/// The import graph of each test, with its pack (032-548). New content seldom
/// moves a graph: one copy of it goes on, also for a key that is made again
/// every time (032-554, 032-559).
#[derive(Default)]
pub(super) struct Graphs(HashMap<TestFileRef, Graph>);
type Graph = (Option<Arc<[Arc<Imports>]>>, Pack);

impl Graphs {
    pub fn keep(&mut self, old: &mut Self, test: &TestFileRef, key: &mut FileKey, whole: bool) {
        let prior = if whole {
            old.0.remove(test)
        } else {
            old.0.get(test).cloned()
        };
        if let Some((imports, pack)) = prior
            && imports == key.imports
        {
            (key.imports, key.pack) = (imports, pack);
        }
        if whole {
            let graph = (key.imports.clone(), key.pack.clone());
            self.0.insert(test.clone(), graph);
        }
    }
}

#[derive(PartialEq)]
struct Common {
    environment: squeal_keys::environment::EnvironmentRecord,
    installed: String,
    patches: String,
    shared: Vec<(PathId, Option<String>)>,
    walks: Option<Box<[ClosurePath]>>,
}

struct Saved {
    paths: Vec<Name>,
    hashes: Vec<Option<Arc<str>>>,
    views: Vec<ViewRead>,
    runtime: Vec<(PathId, bool, Option<String>)>,
    partial: bool,
    refused: Vec<(String, bool)>,
    missing: Option<Vec<Name>>,
    aliases: Vec<Name>,
    key: FileKey,
}

pub(super) struct Attempt<'a> {
    old: Option<&'a mut Memo>,
    next: Option<&'a mut Memo>,
}
impl Memo {
    pub(super) fn project<'a>(
        &'a mut self,
        old: &'a mut Self,
        project: &ProjectKey,
        shared: &[PathId],
        inputs: &Inputs<'_>,
        whole: bool,
    ) -> io::Result<Attempt<'a>> {
        let name = &project.environment.descriptor.project;
        let common = Common {
            environment: project.environment.clone(),
            installed: project.installed.clone(),
            patches: project.patches.clone(),
            shared: shared
                .iter()
                .map(|&id| Ok((id, inputs.hash(crate::keying::path(inputs.ledger, id)?)?)))
                .collect::<io::Result<_>>()?,
            walks: project.walk_files.clone(),
        };
        let same = old.projects.get(name) == Some(&common);
        self.projects.insert(name.clone(), common);
        Ok(Attempt {
            old: same.then_some(old),
            next: whole.then_some(self),
        })
    }
}

impl Inputs<'_> {
    pub(super) fn cached_file(
        &self,
        source: &DiskInstall,
        mut file: File<'_>,
        scope: (&ProjectKey, &[PathId]),
        dependencies: String,
        hashes: &mut HashMap<PathId, String>,
        attempt: Option<&mut Attempt<'_>>,
    ) -> io::Result<FileKey> {
        let (project, shared) = scope;
        let test = &file.closure.test_file;
        // The plan can omit node_modules from closure segments. A memo hit
        // must never skip the independent existence check for the test.
        let at = self.id(&test.path)?;
        if !matches!(self.ledger.hash(at), Content::Present(_)) && !self.beyond.contains(&at) {
            return Err(invalid(format!("missing test {test:?}")));
        }
        let imports = file.imports.take();
        self.imports(source, &file.closure.imports, &imports, hashes)?;
        let imports = imports.map(Into::into);
        // A glob expansion or gitfile may need additional proof. Always
        // rebuild those, as well as a remote machine's selection.
        let Some(attempt) = attempt.filter(|_| {
            let of_git = [&[GIT_ENTRY_PATH][..], &IN_GIT].concat();
            let mut of_git = of_git.into_iter().filter_map(|p| self.names.find(p));
            file.closure.globs.is_none() && !of_git.any(|p| file.paths.contains(&p))
        }) else {
            return self.file(source, file, project, shared, dependencies, imports);
        };
        let inputs = file
            .paths
            .iter()
            .map(|&p| Ok(self.fact(p)?.segment.clone()))
            .collect::<io::Result<Vec<_>>>()?;
        let views = file
            .paths
            .iter()
            .filter(|&&p| self.names.listing(p))
            .map(|&p| self.view_of(p))
            .collect::<Vec<_>>();
        let runtime = file
            .runtime
            .iter()
            .map(|(p, &create)| Ok((self.id(p)?, create, self.hash(p)?)))
            .collect::<io::Result<Vec<_>>>()?;
        let missing = self.missing(&file)?;
        // Drain the old rows as a whole listing goes, even on a miss. A
        // first part only borrows them, and keeps no second set.
        let taken;
        let saved = if attempt.next.is_some() {
            taken = attempt.old.as_mut().and_then(|m| m.files.remove(test));
            taken.as_ref()
        } else {
            taken = None;
            attempt.old.as_ref().and_then(|m| m.files.get(test))
        };
        if let Some(saved) = saved
            && saved.key.dependencies == dependencies
            && saved.key.imports == imports
            && saved.paths == file.paths
            && saved.hashes == inputs
            && saved.views == views
            && saved.runtime == runtime
            && saved.partial == file.partial
            && saved.key.outside == file.outside
            && saved.refused == file.refused
            && saved.missing == missing
            && saved.aliases == file.aliases
            && saved.key.declared.len() == file.declared.len()
            && saved
                .key
                .declared
                .iter()
                .zip(&file.declared)
                .all(|(&id, &p)| self.id(self.names.text(p)).ok() == Some(id))
            && saved
                .key
                .closure
                .iter()
                .zip(&file.paths)
                .all(|(entry, &p)| self.fact(p).is_ok_and(|f| f.entry == *entry))
        {
            // A directory and an absent path have the same ledger hash.
            // Never reuse the previous end-of-run check of a created file.
            let mut key = saved.key.clone();
            key.unmade.clear();
            for (name, &created) in &file.runtime {
                if !self.verify_runtime(source, name, created)? && created {
                    key.unmade.push(self.id(name)?);
                }
            }
            if let (Some(next), Some(row)) = (&mut attempt.next, taken) {
                #[cfg(test)]
                {
                    next.hits += 1;
                }
                next.files.insert(test.clone(), row);
            }
            return Ok(key);
        }
        let Some(next) = &mut attempt.next else {
            return self.file(source, file, project, shared, dependencies, imports);
        };
        let (paths, partial) = (file.paths.clone(), file.partial);
        let (refused, aliases) = (file.refused.clone(), file.aliases.clone());
        let key = self.file(source, file, project, shared, dependencies, imports)?;
        next.files.insert(
            test.clone(),
            Saved {
                paths,
                hashes: inputs,
                views,
                runtime,
                partial,
                refused,
                missing,
                aliases,
                key: key.clone(),
            },
        );
        Ok(key)
    }
}
