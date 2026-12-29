//! `squeal.config.json` as TypeScript's policy loader reads it (`loadPolicy` and `readPolicy` in
//! `src/core/daemon/policy.ts`, the rules of `config-file.ts` and `policy-*.ts`, the defaults of
//! `src/core/types/policy.ts`).
//!
//! [`read_config`] reads the file once ([`ConfigFile`]). [`LoadedPolicy::of`] applies it over
//! the defaults key by key, as `loadPolicy` does: an unknown key or a value its rule refuses is
//! one problem and the default stays, and a list keeps its valid entries. The settled policy is
//! JSON ([`LoadedPolicy::policy`]), in `DEFAULT_POLICY`'s key order, so it is what
//! `JSON.stringify(loadPolicy(root).policy)` prints. [`Policy`] is the four keys `squeal code`
//! reads, typed. The status sections are in [`status`]. The golden contract is
//! `test/contracts/policy/`.

mod background;
mod checks;
mod containers;
mod defaults;
mod deferred;
mod exits;
pub mod facts;
mod file;
mod glob;
mod glob_match;
mod glob_reach;
mod groups;
mod leaves;
mod merge;
mod path;
mod policy;
mod projects;
mod remote;
mod runners;
mod runtime;
mod settle;
mod shape;
pub mod status;
mod text;
pub mod user;
mod v8_json;

use squeal_json::{JsString, Object};

pub use deferred::keying_deferred;
pub use exits::worktree_exits;
pub use file::{
    ConfigFile, POLICY_FILE, load_bounded_policy, node_error, read_background, read_config,
};
pub use glob_match::InputMatcher;
pub use glob_reach::InputReach;
pub use groups::{ResolvedGroup, SLOW_GROUP, TESTS_GROUP};
pub use policy::{ComplexityPolicy, CoveragePolicy, Policy};
pub use runners::Kind;
pub use v8_json::parse_error as json_parse_error;

/// What `loadPolicy(root)` returns (`LoadedPolicy` in `src/core/types/policy.ts`).
#[derive(Debug, Clone, PartialEq)]
pub struct LoadedPolicy {
    /// The policy with every default applied, settled; JSON in `DEFAULT_POLICY`'s key order.
    pub policy: Object,
    /// One line per unknown key, value its rule refuses, or entry left out, in the loader's order.
    pub problems: Vec<JsString>,
    /// The file exists and cannot be read, is not JSON or is not an object.
    pub unparsed: bool,
    /// The path of each key the loader does not know, each also among `problems`.
    pub unknown_keys: Vec<JsString>,
    /// A background engine must keep these sections rather than substituting
    /// defaults that could change a key or release a manual test.
    previous: Vec<&'static str>,
    /// A hold or fallback reported from the exact bytes that failed validation.
    safety: background::Safety,
}

impl LoadedPolicy {
    /// `loadPolicy` over a file already read: merged over the defaults, then settled.
    pub fn of(file: &ConfigFile) -> Self {
        Self::load(file, false)
    }

    fn load(file: &ConfigFile, background: bool) -> Self {
        let loaded = merge::load(file, shape::SHAPE, &defaults::unset_exits());
        let mut policy = loaded.value;
        let mut problems = loaded.problems;
        // The background runner can keep a rejected group. Do not promise
        // that it was left out before trying the valid fields (032-1123).
        if background
            && let Some(range) = loaded.check_problems
            && let ConfigFile::Object(raw) = file
            && let merge::Verdict::Kept(_, fields) =
                checks::groups(raw.get("checks").unwrap(), false)
        {
            problems.splice(range, fields);
        }
        settle::jest_names(&mut policy, &mut problems);
        settle::containers(&mut policy, &mut problems);
        settle::checks(&mut policy, &mut problems, !background);
        exits::with_exits(&mut policy);
        Self {
            policy,
            problems,
            unparsed: loaded.unparsed,
            unknown_keys: loaded.unknown_keys,
            safety: background::Safety::default(),
            previous: loaded
                .rejected
                .into_iter()
                .filter(|k| matches!(*k, "inputs" | "runtimeFiles" | "env" | "remote"))
                .collect(),
        }
    }

    /// The defaults with no problem: what a missing file gives.
    pub fn defaults() -> Self {
        Self::of(&ConfigFile::Missing)
    }

    /// The four keys `squeal code` reads.
    pub fn typed(&self) -> Policy {
        Policy::from_settled(&self.policy)
    }
}

/// `loadPolicy(root)`: the worktree's `squeal.config.json` read and settled.
pub fn load_policy(root: &std::path::Path) -> LoadedPolicy {
    LoadedPolicy::of(&read_config(root))
}

/// `readPolicy(root)`, as far as `squeal code` reads it.
pub fn read_policy(root: &std::path::Path) -> Policy {
    load_policy(root).typed()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_default_policy() {
        let loaded = LoadedPolicy::defaults();
        assert!(loaded.problems.is_empty() && !loaded.unparsed && loaded.unknown_keys.is_empty());
        let daemon = squeal_json::to_string(&loaded.policy.get("daemon").unwrap().clone());
        assert_eq!(daemon, r#"{"idleExitMinutes":60,"unusedExitMinutes":30}"#);
        assert_eq!(loaded.typed(), Policy::default());
    }
}
