use super::sets::{
    Entries,
    Family::{self, *},
    array, directory, invalid, marker, text,
};
use super::{replay::Additions, splice::Map};
use rusqlite::{Connection, Error, OptionalExtension, Result, Statement, Transaction};
use squeal_engine::{
    assembly::{WorktreeEngine, Write},
    keying::GlobListings,
    paths::validate,
};
use squeal_json::{Value, object, parse};
use squeal_keys::js::{compare_utf16, sort_utf16};
use squeal_store::repos::TestFileRef;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io,
};

const STAMP: &str = "dev.inventory.growth";
/// The folders that stand for names that were below them (`old_names.rs`). It is
/// written before an engine reads the record, and never by a run.
pub(super) const STAND_INS: &str = "dev.inventory.standIns";

/// Shared inputs, including those from delisted tests and projects absent from this root.
pub struct Shared {
    pub stamp: u64,
    pub observed: Option<Value>,
    pub globs: Vec<GlobListings>,
}

/// If `before` differs from the owner's cursor, `after` cannot be adopted without a reload.
#[derive(Debug, Clone, Copy, Eq, PartialEq)]
pub struct Growth {
    pub before: u64,
    pub after: u64,
}

/// What a delta added to one project.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Grown<'a> {
    /// A startup read or a module's listing can reach any file.
    All,
    /// Reads of these test files, each an input of that file alone.
    Files(BTreeSet<&'a str>),
}

/// Additions, and names that a test file no longer has to hold. No previously
/// read store values or mutation on attempted publication.
#[derive(Default)]
pub struct Delta {
    additions: HashMap<(Family, String), Entries>,
    forgotten: HashMap<TestFileRef, Forgotten>,
}

/// Names that go once, together with the first write of the mark (032-784).
/// Results of before are at keys without it. Those at a key with it can depend
/// on one of the names again, so a second write of this must leave them.
struct Forgotten {
    mark: String,
    paths: HashSet<String>,
}

const GET: &str = "SELECT value FROM meta WHERE key=?";

fn get(query: &mut Statement<'_>, key: &str) -> Result<Option<String>> {
    query.query_row([key], |r| r.get(0)).optional()
}

fn bad(key: &str) -> Error {
    Error::FromSqlConversionFailure(
        0,
        rusqlite::types::Type::Text,
        io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid inventory meta: {key}"),
        )
        .into(),
    )
}

/// Read in the transaction whose freshness is being checked, not on another connection.
pub fn stamp(tx: &Transaction<'_>) -> Result<u64> {
    read_stamp(&mut tx.prepare(GET)?)
}

fn read_stamp(query: &mut Statement<'_>) -> Result<u64> {
    get(query, STAMP)?.map_or(Ok(0), |raw| raw.parse().map_err(|_| bad(STAMP)))
}

impl Delta {
    pub fn capture(engine: &WorktreeEngine) -> io::Result<Self> {
        match engine.pending() {
            Some((_, Write::Inventory(_))) => {
                let mut delta = Self::new(engine.learned(), engine.inventory_globs()?)?;
                for (file, markers) in engine.inventory_expansions()? {
                    delta
                        .entry(Reads, &file.project, &file.path)
                        .extend(markers);
                }
                Ok(delta)
            }
            Some((_, Write::Results(_))) => Self::new(engine.learned(), Vec::new()),
            _ => Err(io::Error::other("no inventory or results pending")),
        }
    }

    fn entry(&mut self, family: Family, project: &str, name: &str) -> &mut Vec<String> {
        self.additions
            .entry((family, project.into()))
            .or_default()
            .entry(name.into())
            .or_default()
    }

    pub(crate) fn new(report: Option<&Value>, globs: Vec<GlobListings>) -> io::Result<Self> {
        let mut out = Self::default();
        for g in globs {
            out.entry(Globs, &g.project, &g.module).extend(g.listings);
        }
        let Some(report) = report else { return Ok(out) };
        if let Some(rows) = report.get("environmentObserved") {
            for row in array(rows)? {
                let items = array(&row["paths"])?;
                if items.is_empty() {
                    continue;
                }
                let paths = out.entry(Startup, text(&row["project"])?, "");
                for path in items {
                    paths.push(text(path)?.into());
                }
            }
        }
        if let Some(rows) = report.get("observed") {
            for row in array(rows)? {
                let file = TestFileRef::from_json(&row["testFile"]).ok_or_else(invalid)?;
                if let Some(forgotten) = row.get("forgotten") {
                    let paths = array(&forgotten["paths"])?.iter();
                    let paths = paths.map(|p| text(p).map(String::from));
                    let forgotten = Forgotten {
                        mark: marker(text(&forgotten["mark"])?),
                        paths: paths.collect::<io::Result<_>>()?,
                    };
                    out.forgotten.insert(file.clone(), forgotten);
                }
                for (field, family) in [
                    ("paths", Reads),
                    ("rewritten", Reads),
                    ("directories", Reads),
                    ("recursive", Recursive),
                    ("direct", Direct),
                    ("modules", Modules),
                ] {
                    let Some(items) = row.get(field) else {
                        continue;
                    };
                    let items = array(items)?;
                    if items.is_empty() {
                        continue;
                    }
                    let paths = out.entry(family, &file.project, &file.path);
                    for item in items {
                        let path = text(item)?;
                        let value = if matches!(field, "directories" | "recursive") {
                            marker(path)
                        } else {
                            path.into()
                        };
                        paths.push(value);
                    }
                }
            }
        }
        Ok(out)
    }

    /// Run once with either batch. Read-modify-write each touched family inside this transaction.
    pub fn merge(&self, tx: &Transaction<'_>) -> Result<Growth> {
        self.merge_projects(tx, &mut Additions::default())
            .map(|(growth, _)| growth)
    }

    /// Only actual additions, not all the projects in a repeated report.
    pub(crate) fn merge_projects(
        &self,
        tx: &Transaction<'_>,
        added: &mut Additions,
    ) -> Result<(Growth, BTreeMap<&str, Grown<'_>>)> {
        let mut projects = BTreeMap::new();
        let mut query = tx.prepare(GET)?;
        let before = read_stamp(&mut query)?;
        let mut put = tx.prepare(
            "INSERT INTO meta(key,value) VALUES (?,?)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
        )?;
        let mut after = before;
        let mut marks: BTreeMap<_, Vec<String>> = BTreeMap::new();
        for ((family, project), adds) in &self.additions {
            let key = family.key(project);
            let raw = get(&mut query, &key)?;
            let map = (raw.as_deref())
                .and_then(|raw| Map::read(*family, raw, adds.keys().map(String::as_str)));
            let mut entries = match (&map, &raw) {
                (Some(map), _) => map.decode(*family),
                (None, Some(raw)) => family.decode(raw),
                (None, None) => Ok(Entries::default()),
            }
            .map_err(|_| bad(&key))?;
            let mut grew = BTreeSet::new();
            let whole = self.additions.get(&(Recursive, project.clone()));
            for (name, additions) in adds {
                let paths = entries.entry(name.clone()).or_default();
                let file = TestFileRef::new(project, name);
                let forgotten = self.forgotten.get(&file);
                let forgotten = forgotten.filter(|f| *family == Reads && !paths.contains(&f.mark));
                if let Some(forgotten) = forgotten {
                    added.forget();
                    paths.retain(|p| !forgotten.paths.contains(p));
                    grew.insert(name.as_str());
                }
                let whole = whole.and_then(|w| w.get(name)).map_or(&[][..], |w| w);
                added.record(*family, project, name, paths, additions, whole);
                let old = paths.len();
                if matches!(family, Direct | Modules) {
                    let held = |p: &&String| {
                        let at = paths.binary_search_by(|old| compare_utf16(old, p));
                        at.is_ok()
                    };
                    let new: Vec<_> = additions.iter().filter(|p| !held(p)).cloned().collect();
                    if !new.is_empty() {
                        let of = marks.entry((project.as_str(), name.as_str()));
                        of.or_default().extend(new);
                    }
                }
                paths.extend_from_slice(additions);
                sort_utf16(paths);
                paths.dedup();
                if paths.len() > old {
                    grew.insert(name.as_str());
                }
            }
            if !grew.is_empty() {
                after = before.checked_add(1).ok_or_else(|| bad(STAMP))?;
                let text = match &map {
                    Some(map) => map.encode(entries, &grew),
                    None => family.encode(entries),
                };
                put.execute([key, text])?;
                if matches!(family, Direct | Modules) {
                    continue;
                }
                let all = projects
                    .entry(project.as_str())
                    .or_insert_with(|| Grown::Files(BTreeSet::new()));
                match (family, &mut *all) {
                    (Startup | Globs, _) => *all = Grown::All,
                    (_, Grown::Files(files)) => files.extend(grew),
                    (_, Grown::All) => (),
                }
            }
        }
        marked(&mut query, &marks, &mut projects)?;
        if after != before {
            put.execute([STAMP, &after.to_string()])?;
        }
        Ok((Growth { before, after }, projects))
    }
}

/// The mark that a run loaded a file is of the key of a test only where the
/// file is a read of it. Of any other the walk named it, and the mark grows
/// the record alone: no worktree has another key for it (032-1347).
fn marked<'a>(
    query: &mut Statement<'_>,
    marks: &BTreeMap<(&'a str, &'a str), Vec<String>>,
    projects: &mut BTreeMap<&'a str, Grown<'a>>,
) -> Result<()> {
    let mut open: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for &(project, name) in marks.keys() {
        let known = match projects.get(project) {
            Some(Grown::All) => true,
            Some(Grown::Files(files)) => files.contains(name),
            None => false,
        };
        if !known {
            open.entry(project).or_default().push(name);
        }
    }
    for (project, names) in open {
        let key = Reads.key(project);
        let Some(raw) = get(query, &key)? else {
            continue;
        };
        let entries = match Map::read(Reads, &raw, names.iter().copied()) {
            Some(map) => map.decode(Reads),
            None => Reads.decode(&raw),
        };
        let entries = entries.map_err(|_| bad(&key))?;
        let read = |name: &&str| {
            let paths = entries.get(*name).map_or(&[][..], Vec::as_slice);
            let mut new = marks[&(project, *name)].iter();
            new.any(|p| paths.binary_search_by(|old| compare_utf16(old, p)).is_ok())
        };
        let files: BTreeSet<_> = names.into_iter().filter(read).collect();
        if files.is_empty() {
            continue;
        }
        let all = projects.entry(project);
        if let Grown::Files(all) = all.or_insert_with(|| Grown::Files(BTreeSet::new())) {
            all.extend(files);
        }
    }
    Ok(())
}

#[derive(Default)]
struct ReadsForFile {
    paths: Vec<String>,
    directories: Vec<String>,
    recursive: Vec<String>,
    direct: Vec<String>,
    modules: Vec<String>,
}

#[derive(Default)]
pub(super) struct Report {
    files: BTreeMap<(String, String), ReadsForFile>,
    startup: BTreeMap<String, Vec<String>>,
    globs: Vec<GlobListings>,
    stand_ins: Vec<String>,
}

pub(super) const UNION: &str = "SELECT key,value FROM meta WHERE key GLOB 'observed*.*'
        OR key GLOB 'globListings.*' OR key GLOB 'dev.inventory.recursive.*'";

pub(super) fn stand_ins(tx: &Connection) -> Result<Vec<String>> {
    get(&mut tx.prepare(GET)?, STAND_INS)?.map_or(Ok(vec![]), |raw| {
        let list = parse(&raw).ok();
        let list = list.as_ref().and_then(Value::as_array);
        let names = list.map(|l| l.iter().map(|v| v.as_str().map(String::from)).collect());
        names.flatten().ok_or_else(|| bad(STAND_INS))
    })
}

/// Read the full peer union in the same snapshot as its stamp. Malformed evidence is not absence.
pub fn load(tx: &Transaction<'_>) -> Result<Shared> {
    let stamp = stamp(tx)?;
    read(tx, stamp)
}

pub(super) fn read(tx: &Transaction<'_>, stamp: u64) -> Result<Shared> {
    #[cfg(test)]
    super::LOADS.set(super::LOADS.get() + 1);
    let mut report = Report {
        stand_ins: stand_ins(tx)?,
        ..Default::default()
    };
    let mut statement = tx.prepare(UNION)?;
    let mut rows = statement.query([])?;
    while let Some(row) = rows.next()? {
        let key = row.get_ref(0)?.as_str()?;
        let Some((family, project)) = Family::identify(key) else {
            continue;
        };
        let entries = family
            .decode(row.get_ref(1)?.as_str()?)
            .map_err(|_| bad(key))?;
        for (name, paths) in entries {
            report.add(family, project, name, paths);
        }
    }
    report.finish(stamp)
}

impl Report {
    pub(super) fn add(&mut self, family: Family, project: &str, name: String, paths: Vec<String>) {
        if family == Globs {
            self.globs.push(GlobListings {
                project: project.into(),
                module: name,
                listings: paths,
            });
            return;
        }
        if family == Startup {
            self.startup.insert(project.into(), paths);
            return;
        }
        let file = self.files.entry((project.to_owned(), name)).or_default();
        match family {
            Direct => file.direct = paths,
            Modules => file.modules = paths,
            Recursive => {
                file.recursive = paths
                    .iter()
                    .map(|p| directory(p).unwrap().to_owned())
                    .collect()
            }
            Reads => {
                for path in paths {
                    if let Some(dir) = directory(&path)
                        && (path == "./" || validate(dir.as_bytes()).is_ok())
                    {
                        file.directories.push(dir.into());
                    } else {
                        file.paths.push(path);
                    }
                }
            }
            _ => unreachable!(),
        }
    }

    /// The store had this folder (`marker`) before. Only for a test file that
    /// is in the report: all below the folder is new for it.
    pub(super) fn named_before(&mut self, project: &str, name: &str, path: &str) {
        let file = self.files.get_mut(&(project.to_owned(), name.to_owned()));
        if let (Some(file), Some(dir)) = (file, directory(path))
            && file.recursive.iter().any(|d| d == dir)
            && !file.directories.iter().any(|d| d == dir)
        {
            file.directories.push(dir.to_owned());
        }
    }

    pub(super) fn finish(self, stamp: u64) -> Result<Shared> {
        let Self {
            files,
            startup,
            mut globs,
            stand_ins,
        } = self;
        let startup: Vec<_> = startup
            .into_iter()
            .map(|(project, paths)| object! {"project"=>project,"paths"=>paths})
            .collect();
        globs.sort_by(|a, b| {
            compare_utf16(&a.project, &b.project).then_with(|| compare_utf16(&a.module, &b.module))
        });
        let mut observed = Vec::new();
        for ((project, path), f) in files {
            if f.recursive.iter().any(|d| !f.directories.contains(d)) {
                return Err(bad(&Recursive.key(&project)));
            }
            observed.push(object! {
            "testFile"=>TestFileRef::new(project,path).json(), "paths"=>f.paths,
            "directories"=>f.directories,"recursive"=>f.recursive,"direct"=>f.direct,"modules"=>f.modules
        });
        }
        let report =
            (!observed.is_empty() || !startup.is_empty() || !stand_ins.is_empty()).then(|| {
                object! {
                    "observed"=>observed,"environmentObserved"=>startup,"standIns"=>stand_ins
                }
            });
        Ok(Shared {
            stamp,
            observed: report,
            globs,
        })
    }
}
