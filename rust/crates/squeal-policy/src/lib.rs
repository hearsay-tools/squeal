//! `squeal.config.json` as TypeScript's policy loader reads it (`src/core/daemon/policy.ts`,
//! `config-file.ts`, the defaults of `src/core/types/policy.ts`).
//!
//! Slice 1a (spec 032 D10) needs only what `squeal code` reads: `complexity.enabled`,
//! `complexity.threshold`, `complexity.maxFileBytes` and `coverage.enabled`. [`read_config`]
//! reads the file once ([`ConfigFile`]); [`Policy::of`] takes each key by TypeScript's per-key
//! rule, a bad value keeping its default. Row 032-11 adds the full validator (`configProblems`,
//! `ignoredConfig`) over the same [`ConfigFile`], beside [`Policy::of`].

mod file;
mod policy;

pub use file::{ConfigFile, POLICY_FILE, read_config};
pub use policy::{ComplexityPolicy, CoveragePolicy, Policy};

/// The policy of the worktree at `root`: its `squeal.config.json` read by [`read_config`], each
/// key TypeScript's `readPolicy(root)` would apply.
pub fn read_policy(root: &std::path::Path) -> Policy {
    Policy::of(&read_config(root))
}
