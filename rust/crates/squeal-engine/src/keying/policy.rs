//! Read only the settled policy. An ignored path in the ledger because one
//! file observed it must not become a declared input of a different file.
use super::{Observation, invalid, names::Name};
use crate::{listing::Listing, paths::PathId, revision::Ledger};
use squeal_json::{JsString, Value};
use squeal_policy::InputMatcher;
use squeal_store::repos::TestFileRef;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io,
};

/// The rules that select each git name. It depends on the globs and the name
/// alone, so a pass matches only new names: all 12,000 take 0.9 s (032-548).
#[derive(Default)]
pub(super) struct Selection {
    inputs: Option<Value>,
    rules: HashMap<String, Box<[usize]>>,
    /// The git names of the last key step, if a rule selects from them.
    listed: Option<Vec<u8>>,
    #[cfg(test)]
    pub(super) matched: usize,
}

pub(super) struct Rule {
    tests: Option<InputMatcher>,
    inputs: InputMatcher,
}
impl Rule {
    pub fn applies(&self, test: &str) -> bool {
        self.tests.as_ref().is_none_or(|m| m.matches(test))
    }
    pub fn matches(&self, path: &str) -> bool {
        self.inputs.matches(path)
    }
}
struct Runtime<'a> {
    project: &'a str,
    tests: InputMatcher,
    paths: Vec<&'a str>,
    created: bool,
}
pub(super) struct Policy<'a> {
    pub rules: Vec<Rule>,
    selected: Vec<Vec<String>>,
    runtime: Vec<Runtime<'a>>,
    pub observe: bool,
    pub allowlist: BTreeSet<&'a str>,
}
fn bad() -> io::Error {
    invalid("invalid keying policy")
}
fn list(v: &Value) -> io::Result<&[Value]> {
    v.as_array().map(Vec::as_slice).ok_or_else(bad)
}
fn text(v: &Value) -> io::Result<&str> {
    v.as_str().ok_or_else(bad)
}
fn matcher(globs: &Value) -> io::Result<InputMatcher> {
    let globs = list(globs)?
        .iter()
        .map(|g| g.as_js_str().ok_or_else(bad))
        .collect::<io::Result<Vec<&JsString>>>()?;
    InputMatcher::new(globs).map_err(|_| bad())
}
impl Selection {
    /// Whether the last key step would now read the same names. A new name
    /// is not in the ledger, so only a new listing shows it (032-559).
    pub fn stands(&self, listing: &Listing) -> io::Result<bool> {
        match &self.listed {
            None => Ok(true),
            Some(names) => Ok(*names == listing.raw_paths()?),
        }
    }
}
impl<'a> Policy<'a> {
    pub fn read(
        read: &Observation<'a>,
        listing: &Listing,
        known: &mut Selection,
    ) -> io::Result<Self> {
        let field = |name: &str| read.policy.get(name).ok_or_else(bad);
        let mut rules = vec![];
        let inputs = field("inputs")?;
        if let Some(map) = inputs.as_object() {
            for (name, globs) in map.iter() {
                rules.push(Rule {
                    tests: Some(InputMatcher::new([name]).map_err(|_| bad())?),
                    inputs: matcher(globs)?,
                });
            }
        } else if !list(inputs)?.is_empty() {
            rules.push(Rule {
                tests: None,
                inputs: matcher(inputs)?,
            });
        }
        let mut selected = vec![vec![]; rules.len()];
        known.listed = None;
        if !rules.is_empty() {
            let raw = listing.raw_paths()?;
            if !raw.is_empty() && !raw.ends_with(&[0]) {
                return Err(invalid("truncated git names"));
            }
            let mut old = std::mem::take(known);
            if old.inputs.as_ref() != Some(inputs) {
                old.inputs = Some(inputs.clone());
                old.rules.clear();
            }
            known.inputs = old.inputs;
            #[cfg(test)]
            {
                known.matched = old.matched;
            }
            for name in raw
                .split(|&b| b == 0)
                .filter(|n| !n.is_empty() && !n.ends_with(b"/"))
            {
                let name = str::from_utf8(name).map_err(io::Error::other)?;
                let (name, hits) = old.rules.remove_entry(name).unwrap_or_else(|| {
                    #[cfg(test)]
                    {
                        known.matched += 1;
                    }
                    let hits = rules.iter().enumerate().filter(|(_, r)| r.matches(name));
                    (name.to_owned(), hits.map(|(i, _)| i).collect())
                });
                for &rule in &hits {
                    selected[rule].push(name.clone());
                }
                known.rules.insert(name, hits);
            }
            known.listed = Some(raw);
        }
        let mut runtime = vec![];
        for r in list(field("runtimeFiles")?)? {
            runtime.push(Runtime {
                project: text(&r["project"])?,
                tests: matcher(&r["tests"])?,
                paths: list(&r["paths"])?
                    .iter()
                    .map(text)
                    .collect::<io::Result<_>>()?,
                created: r.get("createdByRun").and_then(Value::as_bool) == Some(true),
            });
        }
        let mut allowlist = BTreeSet::new();
        for entry in list(&field("env")?["allowlist"])? {
            let name = text(entry)?;
            if name != "__proto__" {
                allowlist.insert(name);
            }
        }
        Ok(Self {
            rules,
            selected,
            runtime,
            allowlist,
            observe: field("observe")?["runtimeInputs"]
                .as_bool()
                .ok_or_else(bad)?,
        })
    }
    // A name can enter or leave git scope without changing the union of
    // exact inputs (e.g. a previously missing import becomes an input).
    pub fn members(&self, ledger: &mut Ledger) -> io::Result<BTreeSet<PathId>> {
        self.selected
            .iter()
            .flatten()
            .map(|name| ledger.intern(name.as_bytes()))
            .collect()
    }
    /// The files that each rule selects.
    pub fn names(
        &self,
        mut add: impl FnMut(&str) -> io::Result<Name>,
    ) -> io::Result<Vec<Vec<Name>>> {
        let rule = |paths: &Vec<String>| paths.iter().map(|p| add(p)).collect();
        self.selected.iter().map(rule).collect()
    }
    pub fn declared(&self, test: &str, selected: &[Vec<Name>]) -> impl Iterator<Item = Name> {
        self.rules
            .iter()
            .zip(selected)
            .filter(move |(r, _)| r.applies(test))
            .flat_map(|(_, names)| names.iter().copied())
    }
    pub fn runtime(&self, file: &TestFileRef) -> BTreeMap<String, bool> {
        let mut selected = BTreeMap::new();
        for r in &self.runtime {
            if r.project == file.project && r.tests.matches(&file.path) {
                for &path in &r.paths {
                    *selected.entry(path.into()).or_insert(true) &= r.created;
                }
            }
        }
        selected
    }
}
