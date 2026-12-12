//! Read only the settled policy. An ignored path in the ledger because one
//! file observed it must not become a declared input of a different file.
use super::{Observation, invalid};
use crate::{paths::PathId, revision::Ledger};
use squeal_json::{JsString, Value};
use squeal_policy::InputMatcher;
use squeal_store::repos::TestFileRef;
use squeal_wire::tree::Tree;
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsStr,
    io,
};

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
    pub env: Vec<(String, String)>,
    pub ci: bool,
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
impl<'a> Policy<'a> {
    pub fn read(read: &Observation<'a>) -> io::Result<Self> {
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
        if !rules.is_empty() {
            let env = read.env.vars().clone().into_iter().collect::<Vec<_>>();
            let tree = Tree {
                root: read.env.root(),
                git: read.env.git(),
                env: &env,
                temp_dir: read.env.temp(),
                timeout: read.git_timeout,
            };
            let raw = tree.raw_paths()?;
            if !raw.is_empty() && !raw.ends_with(&[0]) {
                return Err(invalid("truncated git names"));
            }
            for name in raw
                .split(|&b| b == 0)
                .filter(|n| !n.is_empty() && !n.ends_with(b"/"))
            {
                let name = str::from_utf8(name).map_err(io::Error::other)?;
                for (rule, paths) in rules.iter().zip(&mut selected) {
                    if rule.matches(name) {
                        paths.push(name.to_owned());
                    }
                }
            }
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
        let vars = read.env.vars();
        let var = |name: &str| vars.get(OsStr::new(name));
        let mut env = vec![];
        let mut names = BTreeSet::new();
        for entry in list(&field("env")?["allowlist"])? {
            let name = text(entry)?;
            if name != "__proto__"
                && names.insert(name)
                && let Some(value) = var(name)
            {
                env.push((
                    name.into(),
                    value
                        .to_str()
                        .ok_or_else(|| invalid(format!("non-Unicode value of {name}")))?
                        .into(),
                ));
            }
        }
        let ci = var("CI").is_some_and(|s| !s.is_empty() && s != "false")
            || [
                "GITHUB_ACTIONS",
                "GITLAB_CI",
                "CIRCLECI",
                "BUILDKITE",
                "TF_BUILD",
                "JENKINS_URL",
                "TEAMCITY_VERSION",
                "BITBUCKET_COMMIT",
                "DRONE_BUILD_EVENT",
            ]
            .iter()
            .any(|n| var(n).is_some_and(|s| !s.is_empty()));
        Ok(Self {
            rules,
            selected,
            runtime,
            env,
            ci,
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
    pub fn declared(&self, test: &str) -> impl Iterator<Item = &str> {
        self.rules
            .iter()
            .zip(&self.selected)
            .filter(move |(r, _)| r.applies(test))
            .flat_map(|(_, paths)| paths.iter().map(String::as_str))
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
