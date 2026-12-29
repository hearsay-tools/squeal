//! Read the acknowledged ledger and views. Disk reads here are additional
//! evidence, never a substitute for an unobserved file or directory.
use super::{
    FileKey, Index, ProjectKey, directory,
    index::ClosurePath,
    invalid,
    names::{Each, Name, Names},
    plan::{File, Plan, Project},
};
use crate::{
    install::{DiskInstall, lockfile},
    listing::Listing,
    paths::PathId,
    revision::{Content, Ledger},
};
use squeal_json::{array, to_string};
use squeal_keys::{
    check_key::{TestFile, encode_segment, key_from_segments, runtime_identity},
    environment::{KEY_FORMAT_VERSION, environment_record},
    files::{ABSENT_LISTING, GitEntry, git_entry_hash},
    js::sort_utf16,
    packages::{EntryKind, InstallSource, ReadLinked, RunnerPackages, installed_dependencies},
    walk::{ViewRead, walk_view},
};
mod imports;
mod memo;
mod sums;
use memo::Graphs;
pub(super) use memo::Memo;
use std::{
    cell::Cell,
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io,
    sync::Arc,
};
use sums::Sums;

#[cfg(test)]
thread_local! {
    static VIEWS: Cell<usize> = const { Cell::new(0) };
}

struct Inputs<'a> {
    ledger: &'a Ledger,
    listing: &'a Listing,
    names: &'a Names,
    facts: Each<Fact>,
    /// `.git` is a directory. Read once, so that each key and `Index::stands`
    /// speak of the same moment.
    git: Option<bool>,
    sums: &'a Sums,
    /// Files on disk that git does not describe.
    beyond: HashSet<PathId>,
}
/// One name of a closure in this pass.
struct Fact {
    segment: Option<Arc<str>>,
    entry: ClosurePath,
    unlisted: bool,
}
/// The TypeScript name of a key's refused observed reads.
const REFUSED_OBSERVED: &str = "squeal-refused-observed/1";
/// See `Observed::marked`. Beside it are the names that the walk did not find.
/// A name adds nothing to a key while it is missing, and neither does a file
/// outside the project. So a run that failed for want of a link had the key of
/// one that has it (032-613).
const MARK: &str = "squeal-outside-git/1";
/// The hash of a directory where an input names a file. No key had it before:
/// a test that found nothing there kept its pass when one appeared (032-609).
const DIRECTORY: &str = "squeal-directory";
/// A segment that no path encodes to. It keys a test apart from every saved
/// result: their trees were listed whole.
fn partial() -> String {
    "//partial\0".into()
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
            let directory = self
                .git
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, ".git is missing"))?;
            return Ok(git_entry_hash(Some(if directory {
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
    /// A directory that cannot be listed still keys in a followed tree, whose
    /// results are refused. Elsewhere it stops the attempt, as in `hash`.
    fn segment(&self, p: &str) -> io::Result<Option<String>> {
        if self.unlisted(p) {
            return Ok(Some(ABSENT_LISTING.into()));
        }
        let hash = self.hash(p)?.map(|h| self.placed(p, h));
        Ok(hash.or_else(|| self.stands(p).then(|| DIRECTORY.into())))
    }
    /// Stable hashes a file of a nested repository too, but does not see an
    /// edit of it while it runs. So it can have saved a result beside the
    /// content of before, and no key here may be one of stable's (032-880).
    fn placed(&self, p: &str, hash: String) -> String {
        match self.listing.nested(self.ledger, p) {
            true => format!("nested:{hash}"),
            false => hash,
        }
    }
    fn stands(&self, p: &str) -> bool {
        !p.ends_with('/')
            && self
                .ledger
                .paths()
                .lookup(p.as_bytes())
                .is_some_and(|id| self.listing.stands(id))
    }
    fn fact(&self, name: Name) -> io::Result<&Fact> {
        self.facts.get(name, || {
            let p = self.names.text(name);
            if self.names.is_top(name) {
                return Ok(Fact {
                    segment: self.listing.top().names.clone(),
                    entry: ClosurePath::Top,
                    unlisted: false,
                });
            }
            Ok(Fact {
                segment: self.segment(p)?.map(Into::into),
                entry: self.walk_path(p)?,
                unlisted: self.unlisted(p),
            })
        })
    }
    fn unlisted(&self, p: &str) -> bool {
        p.ends_with('/')
            && self.listing.hash(self.ledger, p).is_none()
            && self.listing.followed(self.ledger, p)
    }
    fn view(&self, name: &str) -> ViewRead {
        if name.ends_with('/') {
            return match self.listing.view(self.ledger, name) {
                ViewRead::Hash(h) => ViewRead::Hash(self.placed(name, h)),
                other => other,
            };
        }
        match self.hash(name) {
            Ok(Some(h)) => ViewRead::Hash(self.placed(name, h)),
            Ok(None) if self.stands(name) => ViewRead::Unknown,
            Ok(None) => ViewRead::Absent,
            Err(_) => ViewRead::Unknown,
        }
    }
    fn view_of(&self, name: Name) -> ViewRead {
        if self.names.is_top(name) {
            return self.listing.top_view();
        }
        self.view(self.names.text(name))
    }
    /// None in a project without a mark.
    fn missing(&self, file: &File<'_>) -> io::Result<Option<Vec<Name>>> {
        let Some(walk) = &file.walk else {
            return Ok(None);
        };
        let mut missing = vec![];
        for &name in &file.paths {
            if self.fact(name)?.segment.is_none() && walk.binary_search(&name).is_ok() {
                missing.push(name);
            }
        }
        Ok(Some(missing))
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
        imports: Option<Arc<[Arc<super::Imports>]>>,
    ) -> io::Result<FileKey> {
        let text = |name: &Name| self.names.text(*name);
        let test = &file.closure.test_file;
        let mut inputs = BTreeSet::from_iter(shared.iter().copied());
        let mut segments = vec![];
        let mut closure = Vec::with_capacity(file.paths.len());
        let mut listings = vec![];
        let mut top = None;
        let mut loose = String::new();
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
            let fact = self.fact(*name)?;
            let segment = encode_segment(text(name), fact.segment.as_deref());
            let entry = fact.entry.clone();
            match entry {
                ClosurePath::Listing(_) if fact.unlisted => loose.push_str(&segment),
                ClosurePath::Listing(dir) => {
                    listings.push((dir, fact.segment.as_deref().unwrap().into()));
                }
                ClosurePath::File(id) => {
                    inputs.insert(id);
                }
                ClosurePath::Git => loose.push_str(&segment),
                ClosurePath::Top => top = Some((segments.len(), fact.segment.clone())),
            }
            segments.push(segment);
            closure.push(entry);
        }
        for name in &file.aliases {
            inputs.insert(self.id(text(name))?);
        }
        if file.partial {
            segments.push(partial());
            loose.push_str(&partial());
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
        let mut runtime = runtime_identity(&paths, &missing);
        if !file.refused.is_empty() {
            let mut names = Vec::with_capacity(file.refused.len());
            for (name, watched) in &file.refused {
                names.push(name.as_str());
                if *watched {
                    inputs.insert(self.id(name)?);
                }
            }
            runtime = to_string(&array![REFUSED_OBSERVED, names, runtime]);
        }
        if let Some(missing) = self.missing(&file)? {
            let missing: Vec<_> = missing.iter().map(text).collect();
            runtime = to_string(&array![MARK, missing, runtime]);
        }
        let env = &project.environment.hash;
        let keyed = |segments: &[String]| {
            let test = TestFile {
                project: &test.project,
                path: &test.path,
            };
            key_from_segments(env, test, segments, &dependencies, &runtime)
        };
        let key = keyed(&segments);
        let top = top.map(|(at, names)| {
            segments.remove(at);
            let names = names.ok_or_else(|| invalid("unknown names of the worktree itself"));
            names.map(|names| (names, keyed(&segments)))
        });
        let (top, bare) = top.transpose()?.unzip();
        let view = if file.partial {
            None
        } else {
            let paths = file.paths.iter().map(text).collect::<Vec<_>>();
            let mut names = file.paths.iter();
            #[cfg(test)]
            VIEWS.set(VIEWS.get() + 1);
            walk_view(env, &project.installed, &paths, |_| {
                names.next().map_or(ViewRead::Unknown, |&n| self.view_of(n))
            })
        };

        Ok(FileKey {
            git: closure.contains(&ClosurePath::Git),
            closure: closure.into(),
            key,
            inputs: inputs.into_iter().collect(),
            dependencies,
            runtime,
            loose,
            listings,
            top,
            bare,
            trees: vec![],
            outside: file.outside,
            imports,
            pack: Default::default(),
            view,
            globs: file.closure.globs.is_some(),
            unmade,
            declared: file
                .declared
                .iter()
                .map(|p| self.id(text(p)))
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
// the lazy graph, but share identical consecutive runtime lookups.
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
            .all(|(x, y)| x.from == y.from && x.name == y.name)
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
            replay.record(slot, file.closure.packages.as_ref()?)?;
        }
        Some(replay)
    }

    fn record(&mut self, slot: usize, packages: &RunnerPackages) -> Option<()> {
        // A newly edited runtime import can register a location that changes
        // a later manifest reader's opacity. Replaying old imports misses it.
        // The host also uses `module` for unnamed loads (e.g. a symlink
        // resolving under node_modules/.real). There is no lookup to replay.
        if packages
            .imports
            .iter()
            .chain(&packages.runner)
            .any(|import| import.manifest)
            || packages.builtins.iter().any(|name| name == "module")
        {
            return None;
        }
        if let Some((range, previous)) = self.runs.last_mut()
            && same_runtime(previous, packages)
        {
            range.end += 1;
        } else {
            self.runs.push((slot..slot + 1, copy_packages(packages)));
        }
        Some(())
    }
}

// The graph borrows its source during discovery. Start counting required
// reads only afterwards: optional lock files and scopes may be absent.
type Counts=BTreeMap<&'static str,usize>;
thread_local! { static REPORT: std::cell::RefCell<Option<Vec<Counts>>> = const { std::cell::RefCell::new(None) }; }
fn cpu()->usize {
    let t=rustix::time::clock_gettime(rustix::time::ClockId::ThreadCPUTime);
    t.tv_sec as usize * 1_000_000 + t.tv_nsec as usize/1000
}
fn report(f: impl FnOnce(&mut Counts)) {
    REPORT.with_borrow_mut(|v| if let Some(c)=v.as_mut().and_then(|v|v.last_mut()) {f(c)});
}
struct ReplaySource {
    disk: DiskInstall,
    scans_complete: Cell<bool>,
}

impl InstallSource for ReplaySource {
    fn read(&self, path: &str) -> io::Result<Option<Vec<u8>>> {
        let result = self.disk.read(path);
        report(|m| {
            *m.entry("reads").or_default()+=1;
            if !matches!(result, Ok(Some(_))) {
                let class=if !m.contains_key("lazy") {"pre_missing"} else if result.is_err() {"read_error"} else if path.ends_with("package.json") {"missing_manifest"} else if path.contains("node_modules/.pnpm/") {"missing_pnpm"} else if path.contains("node_modules/") {"missing_module"} else {"missing_other"};
                *m.entry(class).or_default()+=1;
            }
        });
        // DiskInstall also reports a vanished file as Ok(None).
        if !matches!(result, Ok(Some(_))) {
            self.scans_complete.set(false);
        }
        result
    }

    fn entries(&self, dir: &str) -> io::Result<Vec<(String, EntryKind)>> {
        report(|m| *m.entry("entries").or_default()+=1);
        self.disk.entries(dir).inspect_err(|e| {
          report(|m| {
            let class=if !m.contains_key("lazy"){"pre_dir_error"}else if dir.contains("node_modules/.pnpm/"){"pnpm_dir_error"} else if dir.contains("node_modules/"){"module_dir_error"} else {"other_dir_error"};
            *m.entry(class).or_default()+=1;
            if m.contains_key("lazy") && e.kind()==io::ErrorKind::NotFound {*m.entry("dir_enoent").or_default()+=1;}
          });
          self.scans_complete.set(false)
        })
    }

    fn patch_directory_id(&self, path: &str) -> io::Result<Option<String>> {
        report(|m| *m.entry("patch_directory_id").or_default()+=1);
        self.disk.patch_directory_id(path)
    }

    fn modified(&self, path: &str) -> io::Result<Option<f64>> {
        report(|m| *m.entry("modified").or_default()+=1);
        self.disk.modified(path)
    }

    fn read_link(&self, path: &str) -> io::Result<String> {
        report(|m| *m.entry("read_link").or_default()+=1);
        self.disk.read_link(path)
    }

    fn linked(&self, path: &str, read: &mut ReadLinked<'_>) -> io::Result<()> {
        report(|m| *m.entry("linked").or_default()+=1);
        self.disk.linked(path, read)
    }

    fn folder(&self, dir: &str) -> io::Result<String> {
        report(|m| *m.entry("folder").or_default()+=1);
        self.disk.folder(dir)
    }
}

impl Index {
    pub(crate) fn measured(&self, root:&std::path::Path)->io::Result<bool> {
        use std::io::Write as _;
        REPORT.set(Some(vec![]));
        let t=std::time::Instant::now(); let start=cpu();
        let answer=self.installs_match(root);
        let cost=cpu()-start; let wall=t.elapsed().as_micros() as usize;
        let mut f=std::fs::OpenOptions::new().create(true).append(true).open(env!("PROBE_LOG")).unwrap();
        for (i,mut m) in REPORT.take().unwrap().into_iter().enumerate(){
            m.insert("number",i);let _=f.write_all(format!("split {:?}\n",m).as_bytes());
        }
        let m=BTreeMap::from([("cpu_us",cost),("wall_us",wall),("error",answer.is_err() as usize),("equal",matches!(&answer,Ok(true)) as usize)]);
        let _=f.write_all(format!("cost {:?}\n",m).as_bytes());
        answer
    }
    /// A matching lock alone proves neither pnpm graph selection nor npm
    /// package transparency. Replay just the installed inputs of `build`.
    pub(crate) fn installs_match(&self, root: &std::path::Path) -> io::Result<bool> {
        let (users, same) = self.users_of_moved(root, None)?;
        Ok(same && users.is_empty())
    }

    /// The files that no longer have the same packages or cannot be shown to,
    /// by their place in `rows`. Then if every install is the same as a whole.
    /// `of`: as if this linked folder had moved.
    pub(crate) fn users_of_moved(
        &self,
        root: &std::path::Path,
        of: Option<&str>,
    ) -> io::Result<(BTreeSet<usize>, bool)> {
        let (mut users, mut same) = (BTreeSet::from_iter(0..self.rows().len()), true);
        for (name, project) in &self.projects {
            REPORT.with_borrow_mut(|v| if let Some(v)=v{v.push(project.counts.clone());});
            report(|m|{m.insert("no_replay",project.replay.is_none() as usize);});
            let Some(replay) = &project.replay else {
                same = false;
                continue;
            };
            let source = ReplaySource {
                disk: DiskInstall::new(root)?.apart(of),
                scans_complete: Cell::new(false),
            };
            let deps = installed_dependencies(&source, &replay.root)?;
            source.scans_complete.set(true);
            report(|m| {m.insert("lazy",1);m.insert("replay_note",deps.note.is_some() as usize);});
            let proven = deps.note.is_none() && project.note.is_none();
            let mut keys = deps.dependency_keys(Some(&replay.environment));
            same &= keys.installed == project.installed;
            report(|m|{
              m.insert("install_diff",(keys.installed != project.installed) as usize);
              m.insert("environment_diff",(keys.environment != project.environment.descriptor.installed_dependencies) as usize);
            });
            let mut kept = vec![];
            if proven && keys.environment == project.environment.descriptor.installed_dependencies {
                for (range, packages) in &replay.runs {
                    let segment = keys.of(Some(packages));
                    report(|m|*m.entry("segments").or_default()+=range.len());
                    kept.extend(range.clone().filter(|&at| {
                        (self.rows().get(at)).is_some_and(|((owner, _), file)| {
                            owner == name && file.dependencies == segment
                        })
                    }));
                }
            }
            // A failed lazy read can produce the same opaque fallback as a
            // successful scan. Consume the source only after the last `of`.
            drop(keys);
            source.disk.finish()?;
            report(|m|{
                m.insert("incomplete",(!source.scans_complete.get()) as usize);
                m.insert("segment_equal",kept.len());
            });
            if source.scans_complete.get() {
                kept.iter().for_each(|at| _ = users.remove(at));
            }
        }
        Ok((users, same))
    }
}

mod build;
pub(super) use build::build;

#[cfg(test)]
mod differential;
