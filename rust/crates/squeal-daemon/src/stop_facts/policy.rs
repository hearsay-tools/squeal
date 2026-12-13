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
        let policy = Self::resolve(env.root(), ext.policy(), sides)?;
        if ext.worktree() != policy.worktree {
            return Err(Error::InvalidQuery);
        }
        Ok(policy)
    }
    fn resolve(
        root: &std::path::Path,
        policy: &squeal_policy::LoadedPolicy,
        sides: &Sides,
    ) -> Result<Self> {
        let worktree = squeal_keys::files::worktree_id(root.to_str().ok_or(Error::InvalidQuery)?);
        let loaded = &policy.policy;
        let groups = PolicyFacts::of(root, policy).map_err(|_| Error::InvalidQuery)?;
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
    pub(super) fn required_tests(&self) -> Result<Vec<&str>> {
        self.groups
            .groups()
            .iter()
            .filter(|g| g.select_kind() != "lint" && g.stop_requires)
            .map(|g| g.name.as_str().ok_or(Error::InvalidQuery))
            .collect()
    }

    /// First Stop can skip a speculative clean-HEAD probe without required groups.
    #[cfg(feature = "daemon-allocator")]
    pub(crate) fn has_required(&self) -> Result<bool> {
        Ok(!self.required_tests()?.is_empty() || !self.lint_groups.is_empty())
    }

    /// For an unguarded registered main StopSlow only. Record the wait on Some
    /// before looking at hold counts, result evidence or side-store availability.
    pub fn begin_slow(
        &self,
        harness: Harness,
        started: u64,
        turn: u64,
    ) -> Result<Option<stop::Slow>> {
        let tests = self.required_tests()?;
        let lint: Vec<_> = self.lint_groups.iter().map(String::as_str).collect();
        let required = stop::Required {
            tests: &tests,
            lint: &lint,
            ..Default::default()
        };
        Ok(stop::Slow::begin(
            harness,
            started,
            turn,
            self.slow_wait_ms,
            &required,
        ))
    }

    pub fn lint_group(&self, tool: &str) -> Option<&str> {
        self.lint.get(tool).map(String::as_str)
    }
}

#[test]
fn begin_slow_is_policy_only_and_respects_first_lint_owner() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    for (json, enabled) in [
        (r#"{}"#, false),
        (
            r#"{"checks":[{"name":"suite","runner":"nodeTest","at":"stop"}]}"#,
            true,
        ),
        (
            r#"{"lint":{"enabled":true},"checks":[{"name":"last","lint":true,"at":"stop"}]}"#,
            true,
        ),
        (
            r#"{"lint":{"enabled":true},"checks":[{"name":"first","lint":true,"at":"manual"},{"name":"last","lint":true,"at":"stop"}]}"#,
            false,
        ),
    ] {
        std::fs::write(root.join("squeal.config.json"), json).unwrap();
        let loaded = squeal_policy::load_policy(root);
        assert!(loaded.problems.is_empty(), "{:?}", loaded.problems);
        let sides = crate::hook_registration::sides(&loaded).unwrap();
        let policy = Policy::resolve(root, &loaded, &sides).unwrap();
        #[cfg(feature = "daemon-allocator")]
        assert_eq!(policy.has_required().unwrap(), enabled);
        let slow = policy.begin_slow(Harness::Codex, 9, 3).unwrap();
        assert_eq!(slow.map(|s| s.deadline()), enabled.then_some(3_600_009));
        assert!(policy.begin_slow(Harness::Pi, 9, 3).unwrap().is_none());
    }
}
