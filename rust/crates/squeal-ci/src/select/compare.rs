//! Commit diffs and carry-state snapshots present the same evidence to the prover.
use super::config::{self, Config, Rule};
use squeal_json::Value;
use std::collections::{HashMap, HashSet};

pub(super) struct Tree {
    pub commit: String,
    pub paths: Vec<String>, // ls-tree order determines the first trigger and new project.
    pub files: HashMap<String, String>,
    pub trees: HashMap<String, String>,
    pub config: Config,
}

#[derive(Default)]
pub(super) struct Comparison {
    pub added_paths: Vec<String>,
    pub added: HashSet<String>,
    pub blocked: Option<String>,
    pub rules: Vec<Rule>,
    pub changed: HashSet<String>,
    // In a diff these sets name changes. With carry state they name *unchanged*
    // paths: absence of evidence must never prove an input unchanged.
    listings: HashSet<String>,
    unchanged: Option<HashSet<String>>,
}

pub(super) fn trigger(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    matches!(
        name,
        "pnpm-lock.yaml"
            | "package-lock.json"
            | "yarn.lock"
            | "bun.lock"
            | "bun.lockb"
            | "uv.lock"
            | "poetry.lock"
            | ".npmrc"
            | "pnpm-workspace.yaml"
            | ".node-version"
            | ".nvmrc"
            | ".python-version"
            | "pyproject.toml"
    ) || (name.starts_with("requirements") && name.ends_with(".txt"))
}
impl Comparison {
    pub fn differs(&self, path: &str) -> bool {
        if path.ends_with('/') {
            return self.listings.contains(path) != self.unchanged.is_some();
        }
        match &self.unchanged {
            Some(same) => !same.contains(path),
            None => self.changed.contains(path),
        }
    }
    pub fn commit(diff: &str, from: Config, to: &Tree) -> Self {
        let mut c = Self::default();
        let mut fields = diff.split('\0');
        while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
            c.changed.insert(path.to_owned());
            if status.starts_with('A') {
                c.added_paths.push(path.to_owned());
                c.added.insert(path.to_owned());
            }
            if status.starts_with(['A', 'D']) {
                c.listings.insert("./".into());
                for (i, _) in path.match_indices('/') {
                    c.listings.insert(path[..=i].to_owned());
                }
            }
            if c.blocked.is_none() && trigger(path) {
                c.blocked = Some(format!("global-trigger: {path}"));
            }
        }
        if c.blocked.is_none()
            && (from.rules.is_none()
                || (c.changed.contains(config::FILE) && from.hash != to.config.hash))
        {
            c.blocked = Some(config::TRIGGER.into());
        }
        c.rules = from.rules.unwrap_or_default();
        c
    }
    pub fn carry(state: &Value, to: &Tree) -> Option<Self> {
        let blobs = oids(&state["blobs"], true)?;
        let trees = oids(&state["trees"], false)?;
        let triggers = oids(&state["triggers"], false)?;
        let config = state["configHash"].as_str()?;
        let inputs = &state["policyInputs"];
        let list = |v: &Value| {
            v.as_array()
                .is_some_and(|a| a.iter().all(|s| s.as_js_str().is_some()))
        };
        if !list(inputs)
            && !inputs
                .as_object()
                .is_some_and(|o| o.iter().all(|(_, v)| list(v)))
        {
            return None;
        }
        let rules = config::rules(inputs);
        let mut c = Self::default();
        let mut same = HashSet::new();
        for (path, oid) in &blobs {
            if *oid == to.files.get(*path).map(String::as_str) {
                same.insert(path.to_string());
            } else {
                c.changed.insert(path.to_string());
            }
        }
        for (path, oid) in trees {
            if oid == to.trees.get(path).map(String::as_str) {
                c.listings.insert(path.into());
            }
        }
        for path in &to.paths {
            let known = blobs.get(path.as_str());
            if known.is_none() {
                c.changed.insert(path.clone());
            }
            if known.is_none_or(Option::is_none) {
                c.added_paths.push(path.clone());
            }
            if known == Some(&None) {
                c.added.insert(path.clone());
            }
            if c.blocked.is_none()
                && trigger(path)
                && triggers.get(path.as_str()).copied().flatten()
                    != to.files.get(path).map(String::as_str)
            {
                c.blocked = Some(format!("global-trigger: {path}"));
            }
        }
        for (key, _) in state["triggers"].as_object()?.iter() {
            let path = key.as_str()?;
            if c.blocked.is_none() && (!trigger(path) || !to.files.contains_key(path)) {
                c.blocked = Some(format!("global-trigger: {path}"));
            }
        }
        if c.blocked.is_none() && (rules.is_none() || to.config.hash.as_deref() != Some(config)) {
            c.blocked = Some(config::TRIGGER.into());
        }
        c.rules = rules.unwrap_or_default();
        c.unchanged = Some(same);
        Some(c)
    }
}

fn oids(v: &Value, nullable: bool) -> Option<HashMap<&str, Option<&str>>> {
    v.as_object()?
        .iter()
        .map(|(p, oid)| {
            Some((
                p.as_str()?,
                if nullable && oid.is_null() {
                    None
                } else {
                    Some(oid.as_str()?)
                },
            ))
        })
        .collect()
}
