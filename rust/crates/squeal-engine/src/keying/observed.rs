//! The monotone observed, startup and per-module glob sets of this registration.
use super::{Directory, Id, Keying, invalid, path};
use crate::{listing::Listing, paths::PathId, revision::Ledger};
use squeal_json::Value;
use squeal_store::repos::TestFileRef;
use squeal_wire::runner::Closure;
use std::{
    collections::{BTreeSet, HashMap},
    io,
};

#[derive(Default)]
pub(super) struct Observed {
    pub startup: HashMap<String, BTreeSet<PathId>>,
    pub files: HashMap<Id, Reads>,
    pub globs: HashMap<Id, Directories>,
}
#[derive(Default)]
pub(super) struct Reads {
    pub paths: BTreeSet<PathId>,
    pub modules: BTreeSet<PathId>,
    pub directories: Directories,
}
#[derive(Default)]
pub(super) struct Directories {
    named: BTreeSet<Directory>,
    recursive: BTreeSet<Directory>,
}
impl Directories {
    fn add(
        &mut self,
        ledger: &mut Ledger,
        dirs: &[String],
        recursive: &[String],
    ) -> io::Result<()> {
        if recursive.iter().any(|d| !dirs.contains(d)) {
            return Err(invalid("recursive read outside directory observations"));
        }
        for d in dirs {
            let id = if d.is_empty() {
                None
            } else {
                Some(ledger.intern(d.as_bytes())?)
            };
            self.named.insert(id);
            if recursive.contains(d) {
                self.recursive.insert(id);
            }
        }
        Ok(())
    }
    pub fn expand(&mut self, ledger: &mut Ledger, listing: &Listing) -> io::Result<Vec<String>> {
        for &dir in &self.recursive {
            let name = dir.map(|id| path(ledger, id)).transpose()?.unwrap_or("");
            for marker in listing.below(ledger, name)? {
                if marker != "./" {
                    self.named.insert(Some(
                        ledger.intern(marker.trim_end_matches('/').as_bytes())?,
                    ));
                }
            }
        }
        self.named
            .iter()
            .map(|id| {
                Ok(match id {
                    None => "./".into(),
                    Some(id) => format!("{}/", path(ledger, *id)?),
                })
            })
            .collect()
    }
}
fn rows<'a>(v: &'a Value, name: &str) -> io::Result<&'a [Value]> {
    match v.get(name) {
        None => Ok(&[]),
        Some(v) => v
            .as_array()
            .map(Vec::as_slice)
            .ok_or_else(|| invalid(format!("invalid {name}"))),
    }
}
fn strings(v: &Value, name: &str) -> io::Result<Vec<String>> {
    rows(v, name)?
        .iter()
        .map(|s| {
            s.as_str()
                .map(String::from)
                .ok_or_else(|| invalid(format!("invalid {name} path")))
        })
        .collect()
}
impl Keying {
    /// Also accepts seed evidence in the shape of the two report fields.
    /// Reassemble after growth, never bless a new input retrospectively.
    pub fn learn(&mut self, ledger: &mut Ledger, report: &Value) -> io::Result<()> {
        self.invalidate();
        for row in rows(report, "environmentObserved")? {
            if row["paths"].as_array().is_none() {
                return Err(invalid("missing startup paths"));
            }
            let project = row["project"]
                .as_str()
                .ok_or_else(|| invalid("missing startup project"))?;
            let set = self.observed.startup.entry(project.into()).or_default();
            for path in strings(row, "paths")? {
                set.insert(ledger.intern(path.as_bytes())?);
            }
        }
        for row in rows(report, "observed")? {
            if row["paths"].as_array().is_none() || row["directories"].as_array().is_none() {
                return Err(invalid("missing observed inputs"));
            }
            let file = TestFileRef::from_json(&row["testFile"])
                .ok_or_else(|| invalid("missing observed file"))?;
            let id = (file.project, ledger.intern(file.path.as_bytes())?);
            let reads = self.observed.files.entry(id).or_default();
            for field in ["paths", "modules", "direct", "rewritten"] {
                for p in strings(row, field)? {
                    let id = ledger.intern(p.as_bytes())?;
                    reads.paths.insert(id);
                    if matches!(field, "modules" | "direct") {
                        reads.modules.insert(id);
                    }
                }
            }
            reads.directories.add(
                ledger,
                &strings(row, "directories")?,
                &strings(row, "recursive")?,
            )?;
        }
        Ok(())
    }
}
impl Observed {
    pub fn see_globs(&mut self, ledger: &mut Ledger, closures: &[Closure]) -> io::Result<()> {
        for c in closures {
            for g in c.globs.iter().flatten() {
                let id = (
                    c.test_file.project.clone(),
                    ledger.intern(g.path.as_bytes())?,
                );
                self.globs
                    .entry(id)
                    .or_default()
                    .add(ledger, &g.directories, &g.recursive)?;
            }
        }
        Ok(())
    }
}
