use super::*;
use crate::{lifecycle::Sides, surfaces::Complexity};
use squeal_policy::facts::PolicyFacts;
use squeal_worktree::WorktreeEnv;
use std::collections::HashMap;

/// Resolve before opening a decision read: PolicyFacts probes the worktree.
pub struct Policy {
    pub(super) worktree: String,
    pub(super) loaded: squeal_json::Object,
    pub(super) groups: PolicyFacts,
    lint: HashMap<String, String>,
    pub(super) lint_groups: Vec<String>,
    pub(super) lint_blocking: bool,
    pub(super) code: Option<Complexity>,
    pub(super) max_holds: u64,
    pub wait_ms: f64,
    pub slow_wait_ms: f64,
}
fn number(v: &Value) -> Result<f64> {
    match v {
        Value::Int(n) => Ok(*n as f64),
        Value::Real(n) if n.is_finite() => Ok(*n),
        _ => Err(Error::InvalidQuery),
    }
}
impl Policy {
    pub fn read(env: &WorktreeEnv, ext: &External, sides: &Sides) -> Result<Self> {
        let worktree =
            squeal_keys::files::worktree_id(env.root().to_str().ok_or(Error::InvalidQuery)?);
        if ext.worktree() != worktree {
            return Err(Error::InvalidQuery);
        }
        let loaded = &ext.policy().policy;
        let groups = PolicyFacts::of(env.root(), ext.policy()).map_err(|_| Error::InvalidQuery)?;
        let stop = loaded.get("stop").ok_or(Error::InvalidQuery)?;
        let l = loaded.get("lint").ok_or(Error::InvalidQuery)?;
        let mut lint = HashMap::new();
        let mut lint_groups = vec![];
        if sides.lint {
            let checks = loaded
                .get("checks")
                .and_then(Value::as_array)
                .ok_or(Error::InvalidQuery)?;
            for tool in l["tools"].as_array().ok_or(Error::InvalidQuery)? {
                // Resolve ownership *before* filtering by Stop. The first
                // matching group can own this tool at another moment.
                let owner = checks.iter().position(|c| {
                    c["lint"].as_bool() == Some(true)
                        || c["lint"]
                            .as_array()
                            .is_some_and(|tools| tools.contains(tool))
                });
                if let Some(group) = owner
                    .map(|n| &groups.groups()[n])
                    .filter(|g| g.stop_requires)
                {
                    let name = group.name.as_str().ok_or(Error::InvalidQuery)?.to_owned();
                    if !lint_groups.contains(&name) {
                        lint_groups.push(name.clone());
                    }
                    lint.insert(tool.as_str().ok_or(Error::InvalidQuery)?.to_owned(), name);
                }
            }
        }
        let blocking = loaded
            .get("complexity")
            .and_then(|v| v["blocking"].as_bool())
            .ok_or(Error::InvalidQuery)?;
        Ok(Self {
            worktree,
            loaded: loaded.clone(),
            slow_wait_ms: groups.stop_wait_bound_ms(),
            wait_ms: number(&stop["waitMs"])?,
            groups,
            lint,
            lint_groups,
            lint_blocking: sides.lint && l["blocking"].as_bool().ok_or(Error::InvalidQuery)?,
            code: sides.code.filter(|_| blocking),
            max_holds: (number(&stop["maxHolds"])? as u64).max(1),
        })
    }
    pub fn lint_group(&self, tool: &str) -> Option<&str> {
        self.lint.get(tool).map(String::as_str)
    }
}
