//! Read only the settled policy. An ignored path in the ledger because one
//! file observed it must not become a declared input of a different file.
mod unmatched;
use super::{Observation, invalid, names::Name};
use crate::{
    listing::{Listing, RawPaths},
    paths::PathId,
    revision::Ledger,
};
use squeal_json::{JsString, Value};
use squeal_policy::{InputMatcher, InputReach};
use squeal_store::repos::TestFileRef;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io,
    sync::Arc,
};
use unmatched::Hit;

/// The rules that select each git name. It depends on the globs and the name
/// alone, so a pass matches only new names: all 12,000 take 0.9 s (032-548).
#[derive(Default)]
pub(super) struct Selection {
    inputs: Option<Value>,
    /// Where each rule looks for files that git ignores.
    pub(super) reach: Arc<Vec<InputReach>>,
    rules: HashMap<String, Box<[Hit]>>,
    /// Only which rules apply, not their current files or failures. Indexed
    /// by the literal test name from this Keying's append-only name table.
    tests: HashMap<Name, Box<[usize]>>,
    /// The git names of the last key step, if a rule selects from them.
    listed: Option<RawPaths>,
    #[cfg(test)]
    pub(super) matched: usize,
}

/// So many files that git ignores can be inputs by one rule (032-717). With
/// more, no result of its tests is saved: a pass could not count on them.
const IGNORED: usize = 10_000;

#[cfg(test)]
thread_local! {
    pub(super) static TEST_MATCHES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) struct Rule {
    tests: Option<InputMatcher>,
    test_seen: bool,
    glob_seen: Vec<bool>,
    inputs: InputMatcher,
    reach: InputReach,
}
impl Rule {
    /// Whether it looks into this folder for its files: one that git ignores, or
    /// with a slash one that nobody here may open, where git would list them.
    pub fn reaches(&self, folder: &str) -> bool {
        match folder.strip_suffix('/') {
            Some(shut) => self.reach.opens(shut),
            None => self.reach.names(folder),
        }
    }
    pub fn applies(&self, test: &str) -> bool {
        #[cfg(test)]
        TEST_MATCHES.set(TEST_MATCHES.get() + 1);
        self.tests.as_ref().is_none_or(|m| m.matches(test))
    }
    pub fn matches(&self, path: &str) -> bool {
        self.inputs.matches(path)
    }
}
struct Runtime<'a> {
    unmatched: Option<&'a Value>,
    project: &'a str,
    tests: InputMatcher,
    paths: Vec<&'a str>,
    created: bool,
}
pub(super) struct Policy<'a> {
    pub rules: Vec<Rule>,
    selected: Vec<Vec<String>>,
    /// Why a rule has not all of its files.
    short: Vec<Option<String>>,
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
fn globs(globs: &Value) -> io::Result<Vec<&JsString>> {
    let globs = list(globs)?.iter();
    globs.map(|g| g.as_js_str().ok_or_else(bad)).collect()
}
fn matcher(list: &Value) -> io::Result<InputMatcher> {
    InputMatcher::new(globs(list)?).map_err(|_| bad())
}
fn reach(list: &Value) -> io::Result<InputReach> {
    InputReach::new(globs(list)?).map_err(|_| bad())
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
                    test_seen: false,
                    glob_seen: vec![false; list(globs)?.len()],
                    tests: Some(InputMatcher::new([name]).map_err(|_| bad())?),
                    inputs: matcher(globs)?,
                    reach: reach(globs)?,
                });
            }
        } else if !list(inputs)?.is_empty() {
            rules.push(Rule {
                test_seen: false,
                glob_seen: vec![false; list(inputs)?.len()],
                tests: None,
                inputs: matcher(inputs)?,
                reach: reach(inputs)?,
            });
        }
        let mut selected = vec![vec![]; rules.len()];
        let mut short = vec![None; rules.len()];
        known.listed = None;
        if rules.is_empty() {
            *known = Selection::default();
        }
        if !rules.is_empty() {
            let listed = listing.raw_paths()?;
            let raw = &listed.raw;
            if !raw.is_empty() && !raw.ends_with(&[0]) {
                return Err(invalid("truncated git names"));
            }
            let mut old = std::mem::take(known);
            if old.inputs.as_ref() != Some(inputs) {
                old.inputs = Some(inputs.clone());
                old.reach = Arc::new(rules.iter().map(|r| r.reach.clone()).collect());
                old.rules.clear();
                old.tests.clear();
            }
            known.tests = old.tests;
            known.inputs = old.inputs;
            known.reach = old.reach;
            for (name, why) in listing.unread() {
                for (rule, short) in rules.iter().zip(&mut short) {
                    if rule.reaches(name) {
                        *short = Some(format!("`inputs` name an ignored folder, but {why}"));
                    }
                }
            }
            for shut in &listed.shut {
                let shut = String::from_utf8_lossy(shut);
                for (rule, short) in rules.iter().zip(&mut short) {
                    if rule.reaches(&shut) {
                        *short = Some(format!(
                            "`inputs` name files in {shut}, and Squeal may not open that folder \
                             (permission denied)"
                        ));
                    }
                }
            }
            let mut extra = vec![0; rules.len()];
            let mut at = 0;
            #[cfg(test)]
            {
                known.matched = old.matched;
            }
            for name in raw.split(|&b| b == 0) {
                let ignored = at >= listed.listed;
                at += name.len() + 1;
                if name.is_empty() || name.ends_with(b"/") {
                    continue;
                }
                if ignored && short.iter().all(Option::is_some) {
                    break;
                }
                let name = str::from_utf8(name).map_err(io::Error::other)?;
                let (name, hits) = old.rules.remove_entry(name).unwrap_or_else(|| {
                    #[cfg(test)]
                    {
                        known.matched += 1;
                    }
                    (name.to_owned(), unmatched::hits(&rules, name))
                });
                for hit in &hits {
                    let rule = match *hit {
                        Hit::Rule(i) => i,
                        Hit::Glob(i, g) => {
                            rules[i].glob_seen[g] = true;
                            continue;
                        }
                    };
                    selected[rule].push(name.clone());
                    extra[rule] += usize::from(ignored);
                    if extra[rule] > IGNORED {
                        let why = "`inputs` name more than 10,000 files that git ignores";
                        short[rule] = Some(why.into());
                    }
                }
                known.rules.insert(name, hits);
            }
            for (rule, names) in selected.iter_mut().enumerate() {
                if short[rule].is_some() {
                    names.truncate(names.len() - extra[rule]);
                }
            }
            known.listed = Some(listed);
        }
        let mut runtime = vec![];
        for r in list(field("runtimeFiles")?)? {
            runtime.push(Runtime {
                unmatched: Some(r),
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
            short,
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
    pub fn applicable<'k>(
        &mut self,
        test: Name,
        table: &super::names::Names,
        known: &'k mut Selection,
    ) -> &'k [usize] {
        if self.rules.is_empty() {
            return &[];
        }
        let applicable = known.tests.entry(test).or_insert_with(|| {
            self.rules
                .iter()
                .enumerate()
                .filter(|(_, rule)| rule.applies(table.text(test)))
                .map(|(i, _)| i)
                .collect()
        });
        // Applies to this listing even when a previous listing matched the name.
        for &i in applicable.iter() {
            self.rules[i].test_seen = true;
        }
        applicable
    }
    /// Why this test has not all of the inputs that it is to have.
    pub fn short(&self, applicable: &[usize]) -> Option<String> {
        applicable.iter().find_map(|&i| self.short[i].clone())
    }
    pub fn runtime_notes(&self) -> Vec<String> {
        self.runtime
            .iter()
            .filter_map(|r| r.unmatched)
            .map(|r| {
                let project = squeal_json::to_string(&r["project"]);
                let tests = r["tests"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("runtimeFiles: project {project}, tests {tests}: no current reader")
            })
            .collect()
    }
    pub fn runtime(&mut self, file: &TestFileRef) -> BTreeMap<String, bool> {
        let mut selected = BTreeMap::new();
        for r in &mut self.runtime {
            if r.project == file.project && r.tests.matches(&file.path) {
                r.unmatched = None;
                for &path in &r.paths {
                    *selected.entry(path.into()).or_insert(true) &= r.created;
                }
            }
        }
        selected
    }
}

#[test]
fn a_different_test_name_does_not_inherit_the_last_tests_rules() -> io::Result<()> {
    let mut names = super::names::Names::default();
    let mut known = Selection::default();
    let globs = squeal_json::array!["a*"];
    let mut policy = Policy {
        rules: vec![Rule {
            test_seen: false,
            glob_seen: vec![false],
            tests: Some(matcher(&globs)?),
            inputs: matcher(&globs)?,
            reach: reach(&globs)?,
        }],
        selected: vec![],
        short: vec![],
        runtime: vec![],
        allowlist: BTreeSet::new(),
        observe: true,
    };
    for (path, count) in [("a", 1), ("b", 0), ("a", 1)] {
        let name = names.add(path)?;
        assert_eq!(policy.applicable(name, &names, &mut known).len(), count);
    }
    Ok(())
}
