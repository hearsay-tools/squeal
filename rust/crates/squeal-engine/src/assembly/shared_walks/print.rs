//! What leads the imports of a walk, read from the files of one worktree
//! (032-1082). Equal here and there: the walk that was made there stands here.
//!
//! The parts, for each path that a walk names, for each target of an alias, and
//! up the folders to the root:
//! - the bytes of each path of the walk, or that it is not there;
//! - near names: whatever has the same stem in that folder, whether it is a
//!   file, a folder or a link, and where a link leads;
//! - for a folder, its index files and manifest;
//! - the bytes of `package.json`, `tsconfig.json` and `jsconfig.json`, and
//!   whatever a target of the manifest names;
//! - the names in `node_modules`, and where its links lead;
//! - where each import is of a kind that a mark can rest on, every place that one
//!   is looked for in (`print/named.rs`);
//! - for each package that it imports, whether it is there. A name that led
//!   nowhere, and is a package here, makes the walk another one.
//!
//! For the whole worktree: its links, its tsconfigs with what they extend and
//! refer to, and the files of the public folder. Random projects with one random
//! change each gave 958,418 comparisons without a wrong one (run 52245756022).
use squeal_json::Value;
use squeal_keys::digest::sha256;
use squeal_wire::runner::FileImports;
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    fs, io,
    os::unix::fs::MetadataExt,
    path::{Path, PathBuf},
    rc::Rc,
    sync::Arc,
};

mod named;
pub(super) use named::is_plain;

pub(super) type Digest = [u8; 32];

/// Beyond this many names a worktree is not compared: every file is walked.
const MOST_NAMES: usize = 300_000;

/// Where a manifest says which file stands for its folder, as Vite reads them.
pub(super) const MAIN_FIELDS: [&str; 5] = ["browser", "module", "jsnext:main", "jsnext", "main"];

/// Why a walk cannot be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Undecided;

pub(super) type Decided<T> = Result<T, Undecided>;

/// Not there is an answer. Any other fault is none.
pub(super) fn there<T>(read: io::Result<T>) -> Decided<Option<T>> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(e)
            if matches!(
                e.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            Ok(None)
        }
        Err(_) => Err(Undecided),
    }
}

/// When it last changed in any way, in nanoseconds. A copied or restored file
/// can keep its other time, but not this one.
fn changed(meta: &fs::Metadata) -> i128 {
    i128::from(meta.ctime()) * 1_000_000_000 + i128::from(meta.ctime_nsec())
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    File,
    Folder,
    Link,
}

struct Entry {
    name: String,
    kind: Kind,
}

/// The names of one folder, by lower case and by stem: a file system or a
/// resolver may not tell case.
#[derive(Default)]
struct Names {
    all: Vec<Entry>,
    by_name: HashMap<String, Vec<usize>>,
    by_stem: HashMap<String, Vec<usize>>,
    changed: i128,
}

/// Without its last ending. The dot that hides a name begins none: `.git`, a
/// file in some worktrees and a folder in others, is not near `.agents`.
///
/// `d.js` can mean `d.ts` as well as `d.js.jsx`, and `d.js.jsx` can mean
/// `d.js.jsx.js`. So no ending of a script is left on it: all that one import
/// can mean has the same stem, or that stem is its name.
fn stem(name: &str) -> &str {
    fn cut(name: &str) -> (&str, &str) {
        match name.rfind('.') {
            Some(dot) if dot > 0 => name.split_at(dot),
            _ => (name, ""),
        }
    }
    let (mut bare, _) = cut(name);
    while let (own, ".js" | ".jsx" | ".mjs" | ".cjs") = cut(bare) {
        bare = own;
    }
    bare
}

/// None in a folder that is not there.
fn entries(dir: &Path) -> Decided<Vec<Entry>> {
    let mut all = vec![];
    for entry in there(fs::read_dir(dir))?.into_iter().flatten() {
        let entry = entry.map_err(|_| Undecided)?;
        // No import can be written for a name that is no text.
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };
        if name == ".squeal-logs" {
            continue;
        }
        let kind = entry.file_type().map_err(|_| Undecided)?;
        let kind = match () {
            () if kind.is_symlink() => Kind::Link,
            () if kind.is_dir() => Kind::Folder,
            () => Kind::File,
        };
        all.push(Entry { name, kind });
    }
    Ok(all)
}

impl Names {
    fn read(dir: &Path) -> Decided<Self> {
        // Before the names: a later one moves the time.
        let changed = there(fs::metadata(dir))?.map_or(0, |meta| changed(&meta));
        let mut names = Self {
            all: entries(dir)?,
            changed,
            ..Self::default()
        };
        for (at, e) in names.all.iter().enumerate() {
            let lower = e.name.to_lowercase();
            let near = names.by_stem.entry(stem(&lower).into());
            near.or_default().push(at);
            names.by_name.entry(lower).or_default().push(at);
        }
        Ok(names)
    }

    fn near(&self, name: &str) -> BTreeSet<usize> {
        let lower = name.to_lowercase();
        let bare = stem(&lower);
        [
            self.by_name.get(&lower),
            self.by_name.get(bare),
            self.by_stem.get(bare),
            self.by_stem.get(&lower),
        ]
        .into_iter()
        .flatten()
        .flatten()
        .copied()
        .collect()
    }
}

/// One thing to compare: a path, a folder, or the bytes of a path.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Ask {
    /// The names near this path, and what an import of it as a folder reads.
    Near(String),
    /// The manifests and the packages of this folder. `""` is the root.
    Folder(String),
    Bytes(String),
    /// Whether this folder finds a package of this name.
    Package(String, String),
    /// Where this folder finds that package, and its manifest.
    Place(String, String),
}

/// What is the same for all walks of a project.
pub(super) struct Rules<'a> {
    /// What its aliases name.
    pub targets: &'a [String],
    /// No walk of it gets a mark.
    pub doubted: bool,
}

pub(super) struct Printed {
    pub print: Digest,
    /// When the newest of what it was made from last changed.
    pub changed: i128,
    /// None: the walk has an import that is not known to the end (`named.rs`). A
    /// file can come that takes it over, and the print stays.
    pub proof: Option<Proof>,
}

/// What a mark rests on: all of the print, and every place that an import of the
/// walk is looked for in.
#[derive(Clone, Copy)]
pub(super) struct Proof {
    pub digest: Digest,
    /// As that of the print.
    pub changed: i128,
}

/// Of the answers so far.
#[derive(Default, Clone, Copy)]
struct Total {
    sum: Sum,
    count: u64,
    changed: i128,
}

struct Answer {
    digest: Digest,
    changed: i128,
    next: Vec<u32>,
}

/// What a module adds to the questions of a walk.
type Asks = Decided<Rc<[u32]>>;

/// What one listing compares. Each question is answered once, and nothing is
/// kept for the next listing.
pub(super) struct Tree {
    root: PathBuf,
    names: HashMap<String, Names>,
    ids: HashMap<Ask, u32>,
    asks: Vec<Ask>,
    answers: Vec<Option<Decided<Answer>>>,
    /// Folders that were not looked into: other checkouts, and caches.
    skipped: Vec<String>,
    seen: Vec<u32>,
    round: u32,
    common: Vec<u32>,
    /// When the newest of what all walks of a project share last changed.
    pub newest: i128,
    /// By path, of what `Ask::Bytes` read.
    sha1s: HashMap<String, String>,
    /// From the same bytes: what each module names. None: this cannot tell.
    imports: HashMap<String, Option<Vec<named::Import>>>,
    /// The questions for these. The copy keeps the address its own.
    named: HashMap<*const FileImports, (Arc<FileImports>, Asks)>,
    /// By folder: the name of the package that it is in.
    own_names: HashMap<String, Decided<Option<String>>>,
    /// The links of the worktree outside of `node_modules`.
    links: Vec<String>,
}

/// The sum of the parts, whatever order they were found in.
#[derive(Default, Clone, Copy)]
struct Sum([u64; 4]);

impl Sum {
    fn add(&mut self, digest: &Digest) {
        for (sum, part) in self.0.iter_mut().zip(digest.as_chunks().0) {
            *sum = sum.wrapping_add(u64::from_le_bytes(*part));
        }
    }
    fn close(self, count: u64) -> Digest {
        let mut bytes = [0; 40];
        for (to, part) in bytes.as_chunks_mut::<8>().0.iter_mut().zip(self.0) {
            *to = part.to_le_bytes();
        }
        bytes[32..].copy_from_slice(&count.to_le_bytes());
        sha256(&[&bytes])
    }
}

/// Lengths too, so that no two lists of texts read the same.
pub(super) fn texts<'a>(parts: impl IntoIterator<Item = &'a str>) -> Digest {
    let mut all = Vec::new();
    for part in parts {
        all.extend_from_slice(&(part.len() as u64).to_le_bytes());
        all.extend_from_slice(part.as_bytes());
    }
    sha256(&[&all])
}

fn parent(path: &str) -> &str {
    path.rfind('/').map_or("", |at| &path[..at])
}
fn last(path: &str) -> &str {
    path.rfind('/').map_or(path, |at| &path[at + 1..])
}
fn under(dir: &str, name: &str) -> String {
    match dir {
        "" => name.to_owned(),
        _ => format!("{dir}/{name}"),
    }
}
/// `None`: it leads out of the worktree, or to its root.
fn joined(dir: &str, path: &str) -> Option<String> {
    let mut parts: Vec<&str> = dir.split('/').filter(|p| !p.is_empty()).collect();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    (!parts.is_empty()).then(|| parts.join("/"))
}

impl Tree {
    pub fn new(root: &Path) -> Decided<Self> {
        Ok(Self {
            root: fs::canonicalize(root).map_err(|_| Undecided)?,
            names: HashMap::new(),
            ids: HashMap::new(),
            asks: Vec::new(),
            answers: Vec::new(),
            skipped: Vec::new(),
            seen: Vec::new(),
            round: 0,
            common: Vec::new(),
            newest: 0,
            sha1s: HashMap::new(),
            imports: HashMap::new(),
            named: HashMap::new(),
            own_names: HashMap::new(),
            links: Vec::new(),
        })
    }

    fn at(&self, path: &str) -> PathBuf {
        self.root.join(path)
    }

    /// The links and the tsconfigs of the whole worktree.
    pub fn whole(&mut self) -> Decided<Digest> {
        let mut said = BTreeSet::new();
        let (mut links, mut configs) = (Vec::new(), Vec::new());
        let mut dirs = vec![String::new()];
        let mut count = 0;
        while let Some(dir) = dirs.pop() {
            let names = entries(&self.at(&dir))?;
            count += names.len();
            if count > MOST_NAMES {
                return Err(Undecided);
            }
            let has = |name: &str| names.iter().any(|e| e.name == name);
            if !dir.is_empty() && (has(".git") || has("CACHEDIR.TAG")) {
                self.skipped.push(format!("{dir}/"));
                continue;
            }
            if has(".pnp.cjs") || has(".pnp.js") {
                return Err(Undecided);
            }
            for e in &names {
                let path = under(&dir, &e.name);
                match e.kind {
                    Kind::Link => {
                        if is_tsconfig(&e.name) {
                            configs.push(path.clone());
                        }
                        links.push(path);
                    }
                    Kind::Folder if !matches!(&*e.name, "node_modules" | ".git") => dirs.push(path),
                    Kind::Folder => {}
                    Kind::File if is_tsconfig(&e.name) => configs.push(path),
                    Kind::File => {}
                }
            }
        }
        for link in links {
            if last(&link) == "node_modules" {
                return Err(Undecided); // The packages are another worktree's.
            }
            said.insert(format!("link {link} {}", self.link(&link)?));
            let id = self.id(Ask::Near(link.clone()));
            self.common.push(id);
            self.links.push(link);
        }
        self.tsconfigs(configs, &mut said)?;
        Ok(texts(said.iter().map(String::as_str)))
    }

    /// Every file of a public folder: each can take an import over.
    pub fn served(&mut self, folder: &str) -> Decided<Digest> {
        let mut said = BTreeSet::new();
        let is = |kind: &str| format!("served {folder} {kind}");
        let Some(meta) = there(fs::metadata(self.at(folder)))? else {
            return Ok(texts([&*is("not there")]));
        };
        if !meta.is_dir() {
            return Ok(texts([&*is("a file")]));
        }
        let mut dirs = vec![folder.to_owned()];
        let mut count = 0;
        while let Some(dir) = dirs.pop() {
            self.note(&dir)?;
            for e in entries(&self.at(&dir))? {
                count += 1;
                if count > MOST_NAMES {
                    return Err(Undecided);
                }
                let path = under(&dir, &e.name);
                match e.kind {
                    Kind::Folder => dirs.push(path),
                    _ => {
                        said.insert(path);
                    }
                }
            }
        }
        Ok(texts(
            [&*is("a folder")]
                .into_iter()
                .chain(said.iter().map(String::as_str)),
        ))
    }

    /// With what they extend and refer to, whatever its name: that decides which
    /// imports a compiler drops.
    fn tsconfigs(&mut self, found: Vec<String>, said: &mut BTreeSet<String>) -> Decided<()> {
        let mut open = found;
        let mut done = HashSet::new();
        while let Some(path) = open.pop() {
            if !done.insert(path.clone()) {
                continue;
            }
            self.note(&path)?;
            let Some(bytes) = there(fs::read(self.at(&path)))? else {
                said.insert(format!("config {path} not there"));
                continue;
            };
            let hash = squeal_keys::digest::hex(&sha256(&[&bytes]));
            said.insert(format!("config {path} {hash}"));
            let text = String::from_utf8(bytes).map_err(|_| Undecided)?;
            let json = squeal_json::parse_jsonc(&text).ok_or(Undecided)?;
            let (bases, others) = (list(&json["extends"]), list(&json["references"]));
            // Behind a link a relative name can mean a file here or there.
            if !(bases.is_empty() && others.is_empty())
                && fs::canonicalize(self.at(&path)).ok() != Some(self.at(&path))
            {
                return Err(Undecided);
            }
            for name in bases {
                let name = name.as_str().ok_or(Undecided)?;
                if name.starts_with('.') {
                    open.extend(self.config(&path, name)?);
                } else {
                    self.installed(parent(&path), name)?;
                }
            }
            for to in others {
                let name = to["path"].as_str().ok_or(Undecided)?;
                open.extend(self.config(&path, name)?);
            }
        }
        Ok(())
    }

    /// Each file that this name can mean in the config at `from`: the end may be
    /// left out, and a folder stands for the config in it.
    fn config(&self, from: &str, name: &str) -> Decided<Vec<String>> {
        if name.is_empty() || name.starts_with('/') || name.contains(['\\', ':', '$']) {
            return Err(Undecided);
        }
        let Some(to) = joined(parent(from), name) else {
            // The root itself, or a place outside of it.
            let inside = joined(parent(from), &under(name, "x"));
            return match inside.as_deref() {
                Some("x") => Ok(vec!["tsconfig.json".into()]),
                _ => Err(Undecided),
            };
        };
        let mut all = vec![format!("{to}.json"), under(&to, "tsconfig.json")];
        if !there(fs::metadata(self.at(&to)))?.is_some_and(|m| m.is_dir()) {
            all.push(to);
        }
        Ok(all)
    }

    /// A package that the fingerprint of the installation tells about.
    fn installed(&self, dir: &str, name: &str) -> Decided<()> {
        let no_name = |part: &str| matches!(part, "" | "." | "..");
        if name.split('/').any(no_name) || name.contains(['\\', ':', '$']) {
            return Err(Undecided);
        }
        let words = if name.starts_with('@') { 2 } else { 1 };
        let package: Vec<_> = name.split('/').take(words).collect();
        match self.package(dir, &package.join("/"))? {
            true => Ok(()),
            false => Err(Undecided),
        }
    }

    /// Whether `name` is an installed package above `dir`: not a link to a
    /// folder of the worktree, and there.
    pub fn package(&self, dir: &str, name: &str) -> Decided<bool> {
        let mut dir = dir;
        loop {
            let at = self.at(&under(&under(dir, "node_modules"), name));
            if let Some(meta) = there(fs::symlink_metadata(&at))? {
                if !meta.is_symlink() {
                    return Ok(true);
                }
                let Some(real) = there(fs::canonicalize(&at))? else {
                    return Ok(false);
                };
                return Ok(real.starts_with(self.root.join("node_modules")));
            }
            if dir.is_empty() {
                return Ok(false);
            }
            dir = parent(dir);
        }
    }

    /// The package is there, or nowhere. What Node finds above the worktree or
    /// in a folder of it is neither.
    fn found(&self, dir: &str, name: &str) -> Decided<Answer> {
        let there = self.package(dir, name)?;
        let from = self.at(dir);
        let at = |up: &Path| up.join("node_modules").join(name);
        if !there
            && from
                .ancestors()
                .any(|up| fs::symlink_metadata(at(up)).is_ok())
        {
            return Err(Undecided);
        }
        let said = if there { "there" } else { "nowhere" };
        Ok(Answer {
            digest: texts(["package", dir, name, said]),
            changed: 0,
            next: vec![],
        })
    }

    /// Where a link leads. One that names this worktree by its place names the
    /// same path in another one.
    fn link(&self, path: &str) -> Decided<String> {
        let to = fs::read_link(self.at(path)).map_err(|_| Undecided)?;
        let own = to.strip_prefix(&self.root).ok();
        let text = own
            .map_or_else(|| to.to_str(), Path::to_str)
            .ok_or(Undecided)?;
        Ok(format!(
            "{}{text}",
            if own.is_some() { "<root>/" } else { "" }
        ))
    }

    fn names(&mut self, dir: &str) -> Decided<()> {
        if !self.names.contains_key(dir) {
            let read = Names::read(&self.at(dir))?;
            self.names.insert(dir.to_owned(), read);
        }
        Ok(())
    }

    fn id(&mut self, ask: Ask) -> u32 {
        if let Some(&id) = self.ids.get(&ask) {
            return id;
        }
        let id = u32::try_from(self.asks.len()).expect("fewer than 2^32 paths");
        self.ids.insert(ask.clone(), id);
        self.asks.push(ask);
        self.answers.push(None);
        self.seen.push(0);
        id
    }

    fn answer(&mut self, ask: &Ask) -> Decided<Answer> {
        match ask {
            Ask::Bytes(path) => self.bytes(path),
            Ask::Near(path) => self.near(path),
            Ask::Folder(dir) => self.folder(dir),
            Ask::Package(dir, name) => self.found(dir, name),
            Ask::Place(dir, name) => self.place(dir, name),
        }
    }

    fn bytes(&mut self, path: &str) -> Decided<Answer> {
        let mut at = 0;
        let said = match there(fs::metadata(self.at(path)))? {
            None => "not there".to_owned(),
            Some(meta) if meta.is_file() => {
                at = changed(&meta);
                let bytes = fs::read(self.at(path)).map_err(|_| Undecided)?;
                let sha1 = squeal_keys::digest::sha1_hex(&[&bytes]);
                self.sha1s.insert(path.to_owned(), sha1.clone());
                self.imports.insert(path.to_owned(), named::of(path, bytes));
                sha1
            }
            Some(_) => "no file".to_owned(),
        };
        Ok(Answer {
            digest: texts(["bytes", path, &said]),
            changed: at,
            next: vec![],
        })
    }

    fn near(&mut self, path: &str) -> Decided<Answer> {
        if self.skipped.iter().any(|dir| path.starts_with(&**dir)) {
            return Err(Undecided);
        }
        let (dir, name) = (parent(path), last(path));
        self.names(dir)?;
        let mut said = vec!["near".to_owned(), path.to_owned()];
        let names = &self.names[dir];
        let mut at = names.changed;
        let mut near = Vec::new();
        for i in names.near(name) {
            let e = &names.all[i];
            near.push(match e.kind {
                Kind::Link => format!("{} -> {}", e.name, self.link(&under(dir, &e.name))?),
                Kind::Folder => format!("{}/", e.name),
                Kind::File => e.name.clone(),
            });
        }
        near.sort_unstable();
        said.append(&mut near);
        let mut next = vec![self.id(Ask::Folder(dir.to_owned()))];
        if !dir.is_empty() {
            next.push(self.id(Ask::Near(dir.to_owned())));
        }
        if there(fs::metadata(self.at(path)))?.is_some_and(|m| m.is_dir()) {
            self.names(path)?;
            let inside = &self.names[path];
            at = at.max(inside.changed);
            let index =
                |e: &&Entry| stem(&e.name.to_lowercase()) == "index" || e.name == "package.json";
            let mut index: Vec<_> = (inside.all.iter().filter(index))
                .map(|e| format!("in it {}", e.name))
                .collect();
            index.sort_unstable();
            said.push("a folder".to_owned());
            said.append(&mut index);
            next.push(self.id(Ask::Near(under(path, "package.json"))));
        }
        Ok(Answer {
            digest: texts(said.iter().map(String::as_str)),
            changed: at,
            next,
        })
    }

    fn folder(&mut self, dir: &str) -> Decided<Answer> {
        let mut said = vec!["folder".to_owned(), dir.to_owned()];
        let (mut at, mut next) = (0, vec![]);
        for name in ["package.json", "tsconfig.json", "jsconfig.json"] {
            let path = under(dir, name);
            let Some(meta) = there(fs::metadata(self.at(&path)))? else {
                said.push("not there".into());
                continue;
            };
            if !meta.is_file() {
                said.push("no file".into());
                continue;
            }
            at = at.max(changed(&meta));
            let bytes = fs::read(self.at(&path)).map_err(|_| Undecided)?;
            said.push(squeal_keys::digest::hex(&sha256(&[&bytes])));
            if name == "package.json" {
                for target in targets(&String::from_utf8_lossy(&bytes))? {
                    if let Some(to) = joined(dir, &target) {
                        next.push(self.id(Ask::Near(to)));
                    }
                }
            }
        }
        let modules = under(dir, "node_modules");
        self.packages(&modules, "", dir.is_empty(), &mut said, &mut at)?;
        Ok(Answer {
            digest: texts(said.iter().map(String::as_str)),
            changed: at,
            next,
        })
    }

    /// At the root the fingerprint of the installation tells of the packages,
    /// so only links and scopes are read there.
    fn packages(
        &self,
        modules: &str,
        scope: &str,
        root: bool,
        said: &mut Vec<String>,
        at: &mut i128,
    ) -> Decided<()> {
        let dir = under(modules, scope);
        if there(fs::symlink_metadata(self.at(&dir)))?.is_some_and(|m| m.is_symlink()) {
            return Err(Undecided);
        }
        let mut all = entries(&self.at(&dir))?;
        all.sort_unstable_by(|a, b| a.name.cmp(&b.name));
        for e in all.iter().filter(|e| !e.name.starts_with('.')) {
            let name = under(scope, &e.name);
            if scope.is_empty() && e.name.starts_with('@') && e.kind != Kind::File {
                self.packages(modules, &name, root, said, at)?;
                continue;
            }
            if root && e.kind != Kind::Link {
                continue;
            }
            let path = under(&dir, &e.name);
            // A runner keeps a cache beside the packages, so the time of the
            // folder says nothing about them.
            let meta = fs::symlink_metadata(self.at(&path)).map_err(|_| Undecided)?;
            *at = (*at).max(changed(&meta));
            said.push(match e.kind {
                Kind::Link => format!("{name} -> {}", self.link(&path)?),
                _ => name,
            });
        }
        Ok(())
    }

    /// The fingerprint of a walk over these paths that imports these packages
    /// (`from`, name). The `modules` are those of the paths that it read.
    pub fn print<'a>(
        &mut self,
        paths: impl IntoIterator<Item = &'a str>,
        packages: impl Iterator<Item = (&'a str, &'a str)> + Clone,
        modules: impl IntoIterator<Item = &'a Arc<FileImports>>,
        rules: &Rules<'_>,
    ) -> Decided<Printed> {
        self.round += 1;
        let mut open = self.common.clone();
        for target in rules.targets {
            open.push(self.id(Ask::Near(target.clone())));
        }
        for path in paths {
            open.push(self.id(Ask::Bytes(path.to_owned())));
            open.push(self.id(Ask::Near(path.to_owned())));
        }
        for (from, name) in packages.clone() {
            open.push(self.id(Ask::Package(from.to_owned(), name.to_owned())));
        }
        let mut total = Total::default();
        while let Some(id) = open.pop() {
            self.add(id, &mut total, &mut open)?;
        }
        let (print, changed) = (total.sum.close(total.count), total.changed);
        let proof = match rules.doubted {
            true => None,
            false => self.proof(packages, modules, total).ok(),
        };
        Ok(Printed {
            print,
            changed,
            proof,
        })
    }

    /// What a mark needs beside the print, whose parts are in `total`.
    fn proof<'a>(
        &mut self,
        packages: impl Iterator<Item = (&'a str, &'a str)>,
        modules: impl IntoIterator<Item = &'a Arc<FileImports>>,
        mut total: Total,
    ) -> Decided<Proof> {
        let mut open = vec![];
        for module in modules {
            open.extend(&*self.named(module)?);
        }
        // Also those that no text has, such as the one that JSX needs.
        for (from, name) in packages {
            open.push(self.id(Ask::Place(from.to_owned(), name.to_owned())));
        }
        while let Some(id) = open.pop() {
            self.add(id, &mut total, &mut open)?;
        }
        Ok(Proof {
            digest: total.sum.close(total.count),
            changed: total.changed,
        })
    }

    /// Once for each print.
    fn add(&mut self, id: u32, total: &mut Total, open: &mut Vec<u32>) -> Decided<()> {
        let at = id as usize;
        if self.seen[at] == self.round {
            return Ok(());
        }
        self.seen[at] = self.round;
        if self.answers[at].is_none() {
            let ask = self.asks[at].clone();
            let answer = self.answer(&ask);
            self.answers[at] = Some(answer);
        }
        let answer = self.answers[at].as_ref().unwrap().as_ref();
        let answer = answer.map_err(|e| *e)?;
        total.sum.add(&answer.digest);
        total.count += 1;
        total.changed = total.changed.max(answer.changed);
        open.extend(&answer.next);
        Ok(())
    }
}

impl Tree {
    /// Nothing is at this path.
    pub fn is_free(&self, path: &str) -> bool {
        matches!(there(fs::symlink_metadata(self.at(path))), Ok(None))
    }
    /// Whether a printed walk names this file and it has these bytes.
    pub fn has(&self, path: &str, sha1: &str) -> bool {
        self.sha1s.get(path).is_some_and(|now| now == sha1)
    }

    fn note(&mut self, path: &str) -> Decided<()> {
        let at = there(fs::metadata(self.at(path)))?.map_or(0, |meta| changed(&meta));
        self.newest = self.newest.max(at);
        Ok(())
    }

    /// The bytes of files that no walk names, such as the settings.
    pub fn files(&mut self, paths: &[String]) -> Decided<Digest> {
        let mut said = vec![];
        for path in paths {
            self.note(path)?;
            said.push(path.clone());
            said.push(match there(fs::read(self.at(path)))? {
                Some(bytes) => squeal_keys::digest::sha1_hex(&[&bytes]),
                None => "not there".into(),
            });
        }
        Ok(texts(said.iter().map(String::as_str)))
    }
}

fn list(value: &Value) -> &[Value] {
    match value {
        Value::Null => &[],
        Value::Array(items) => items,
        one => std::slice::from_ref(one),
    }
}

fn is_tsconfig(name: &str) -> bool {
    (name.starts_with("tsconfig") || name.starts_with("jsconfig")) && name.ends_with(".json")
}

/// The paths that a manifest names. Undecided: a pattern of several targets,
/// any of which can come or go for a name that no list holds.
fn targets(text: &str) -> Decided<Vec<String>> {
    // The bytes are compared anyway.
    let Ok(json) = squeal_json::parse(text) else {
        return Ok(vec![]);
    };
    let mut out = vec![];
    for field in MAIN_FIELDS
        .into_iter()
        .chain(["exports", "imports", "source"])
    {
        let mut found = vec![];
        leaves(&json[field], false, &mut found)?;
        let any = MAIN_FIELDS.contains(&field) && field != "browser";
        out.extend(found.into_iter().filter(|t| any || t.starts_with('.')));
    }
    Ok(out)
}

fn leaves(value: &Value, star: bool, out: &mut Vec<String>) -> Decided<()> {
    match value {
        Value::String(text) => {
            let text = text.to_string_lossy();
            if !star && !text.contains('*') && !text.starts_with('#') {
                out.push(text.into_owned());
            }
        }
        Value::Array(_) | Value::Object(_) if star => return Err(Undecided),
        Value::Array(list) => {
            for v in list {
                leaves(v, false, out)?;
            }
        }
        Value::Object(fields) => {
            for (key, v) in fields.iter() {
                leaves(v, key.to_string_lossy().contains('*'), out)?;
            }
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
pub(super) mod tests;
