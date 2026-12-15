//! Consent is a local file read, not runner admission or Docker preflight.
use super::{list, store::StoreView};
use crate::Io;
use squeal_hosts::container::ConsentSettings;
use squeal_json::Value;
use squeal_policy::{Kind, TESTS_GROUP, facts::PolicyFacts};
use squeal_text::posix::normalize;
use squeal_worktree::WorktreeEnv;
use std::{collections::BTreeMap, path::Path};

#[derive(Default)]
pub(super) struct Containers {
    allowed: Vec<String>,
    denied: Vec<String>,
    settings: String,
    /// Names in nodeTest, then pytest order, for each resolved group.
    pub unlisted: Vec<Vec<String>>,
}

fn settings(root: &Path, io: &Io<'_>) -> ConsentSettings {
    let home = (io.env)("HOME")
        .filter(|p| !p.is_empty())
        .unwrap_or_else(squeal_presence::host::home_dir);
    let mut vars = BTreeMap::new();
    let xdg = (io.env)("XDG_CONFIG_HOME").filter(|p| Path::new(p).is_absolute());
    if let Some(dir) = &xdg {
        vars.insert("XDG_CONFIG_HOME".into(), normalize(dir).into());
    }
    // As in status, registration needs absolute paths. Nothing invokes git.
    let env = WorktreeEnv::new(
        root.into(),
        "/tmp".into(),
        io.cwd.join(normalize(&home)),
        "/usr/bin/git".into(),
        None,
        vars,
    )
    .expect("absolute worktree and home");
    let mut settings = ConsentSettings::load(&env);
    // Registration requires absolute paths, but the CLI shows a relative HOME as given.
    if xdg.is_none() && !Path::new(&home).is_absolute() {
        settings.path = normalize(&format!(
            "{}/.config/squeal/containers.json",
            normalize(&home)
        ))
        .into();
    }
    settings
}

impl Containers {
    pub fn read(
        root: &Path,
        common: &Path,
        io: &Io<'_>,
        policy: &Value,
        view: &PolicyFacts,
        store: Option<&StoreView>,
    ) -> Self {
        let mut facts = Self {
            unlisted: vec![Vec::new(); view.groups().len()],
            ..Self::default()
        };
        let targets = policy["containers"].as_object().unwrap();
        if targets.is_empty() {
            return facts;
        }
        let settings = settings(root, io);
        facts.settings = settings.path.display().to_string();
        for (target, _) in targets.iter() {
            if target
                .as_str()
                .is_some_and(|t| settings.allows(root, common, t))
            {
                facts.allowed.push(target.to_string());
            } else {
                facts.denied.push(target.to_string());
            }
        }
        for kind in [Kind::NodeTest, Kind::Pytest] {
            for project in list(&policy[kind.key()]) {
                let Some(target) = project["container"].as_js_str() else {
                    continue;
                };
                let name = project["name"].as_js_str().unwrap().to_string();
                if facts.denied.contains(&target.to_string())
                    || store.is_some_and(|s| !s.listed.contains(&name))
                {
                    facts.owners(policy, view, &project["name"]);
                }
            }
        }
        facts
    }

    // Every matching partial selector can own files. The first whole-project
    // selector (at latest the default tests group) ends the search.
    fn owners(&mut self, policy: &Value, view: &PolicyFacts, project: &Value) {
        let kind = if list(&policy["pytest"])
            .iter()
            .any(|p| &p["name"] == project)
        {
            Kind::Pytest
        } else {
            Kind::NodeTest
        };
        let name = project.as_js_str().unwrap();
        for (group, owned) in view.groups().iter().zip(&mut self.unlisted) {
            if group.name == TESTS_GROUP {
                owned.push(name.to_string());
                break;
            }
            let Some(i) = group.index else { continue };
            let entry = &policy["checks"][i];
            if entry["runner"] != kind.key() || entry.get("project").is_some_and(|p| p != project) {
                continue;
            }
            owned.push(name.to_string());
            if entry.get("tests").is_none() {
                break;
            }
        }
    }

    pub fn line(&self, command: &str) -> Option<String> {
        let mut parts = vec![];
        if !self.denied.is_empty() {
            let flags = self
                .denied
                .iter()
                .map(|t| format!("--allow-container {t}"))
                .collect::<Vec<_>>()
                .join(" ");
            parts.push(format!("{} not allowed in {}; their projects' test files stay unknown until `{command} setup {flags}` allows them and their images exist locally.", self.denied.join(", "), self.settings));
        }
        if !self.allowed.is_empty() {
            let images = if self.allowed.len() == 1 {
                "its image"
            } else {
                "their images"
            };
            parts.push(format!(
                "{} allowed; Squeal never builds or pulls {images}.",
                self.allowed.join(", ")
            ));
        }
        (!parts.is_empty()).then(|| format!("Containers: {}", parts.join(" ")))
    }
}
