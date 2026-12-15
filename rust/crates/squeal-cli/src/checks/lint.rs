//! The first lint group selecting a configured tool owns it. Unclaimed tools
//! retain the implicit edit check, even beside a declared group named `lint`.
use super::list;
use squeal_json::Value;
use std::path::Path;

struct Tool<'a> {
    name: &'a str,
    owner: Option<usize>,
    installed: bool,
}

pub(super) struct Lint<'a> {
    enabled: bool,
    named: bool,
    tools: Vec<Tool<'a>>,
}

impl<'a> Lint<'a> {
    pub fn read(root: &Path, policy: &'a Value) -> Self {
        let groups = list(&policy["checks"]);
        let tools = list(&policy["lint"]["tools"])
            .iter()
            .filter_map(Value::as_str)
            .map(|name| {
                let owner = groups.iter().position(|g| {
                    g["lint"].as_bool() == Some(true) || list(&g["lint"]).iter().any(|t| t == &name)
                });
                // detectLint(root, [], policy) checks existence without loading the package.
                let manifest = format!("node_modules/{name}/package.json");
                let installed = root.ancestors().any(|dir| dir.join(&manifest).exists());
                Tool {
                    name,
                    owner,
                    installed,
                }
            })
            .collect();
        Self {
            enabled: policy["lint"]["enabled"].as_bool() == Some(true),
            named: groups.iter().any(|g| g["name"] == "lint"),
            tools,
        }
    }

    fn selection(&self, owner: Option<usize>) -> Option<String> {
        let mut installed = vec![];
        let mut missing = vec![];
        for tool in self.tools.iter().filter(|t| t.owner == owner) {
            if tool.installed {
                installed.push(tool.name);
            } else {
                missing.push(tool.name);
            }
        }
        if installed.is_empty() {
            return (!missing.is_empty()).then(|| format!("lint with {}", missing.join(" and ")));
        }
        let mut text = format!("lint with {}", installed.join(" and "));
        if !missing.is_empty() {
            text.push_str(&format!(" ({} not installed)", missing.join(", ")));
        }
        Some(text)
    }

    pub fn group(&self, index: usize, selector: &Value) -> (String, Option<&'static str>) {
        let owned = self.selection(Some(index));
        let off = if !self.enabled {
            Some("lint is off (lint.enabled in squeal.config.json)")
        } else if self.tools.is_empty() {
            Some("lint.tools is empty (squeal.config.json)")
        } else if owned.is_none() {
            Some("a check above it owns each of its tools")
        } else {
            None
        };
        let selects = owned.unwrap_or_else(|| {
            if selector.as_bool() == Some(true) {
                return "lint, every tool in lint.tools".into();
            }
            let names: Vec<_> = list(selector).iter().filter_map(Value::as_str).collect();
            format!("lint with {}", names.join(" and "))
        });
        (selects, off)
    }

    pub fn implicit(&self, command: &str) -> Option<String> {
        if !self.enabled {
            return None;
        }
        let selects = self.selection(None)?;
        let mut lines = vec![
            "lint".into(),
            format!("  Selects: {selects}"),
            "  Runs: after each edit, on the edited file".into(),
        ];
        if !self.named {
            lines.push(format!("  Run it now: `{command} run lint --wait 60000`"));
        }
        lines.push(format!("  Findings: `{command} lint`"));
        Some(lines.join("\n"))
    }
}
