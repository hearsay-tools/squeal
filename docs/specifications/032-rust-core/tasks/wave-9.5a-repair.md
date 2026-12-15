# Wave 9.5a Repair (R1): Close Review Blockers B1–B7 and Should-Fix S1–S3

Review: `docs/specifications/032-rust-core/reviews/wave-9.5a.md` (FAIL on `21fc30bbda24968e9cee1f5851e228d075cae3ca`).
Spec: `docs/specifications/032-rust-core/spec.md` (D9, D14, D15).

## Hard Invariants
- Zero edits to TypeScript `src/`, `plugins/`, `docs/board/**`, `Cargo.toml`, or `rust/Cargo.lock`.
- Keep `unsafe_code = "deny"`, files <= ~300 lines, and ONE integration test binary (`tests/remote.rs`).
- Every blocker fix MUST add an explicit regression test reproducing the exact reviewer counterexample and matching live TypeScript behavior.

## Parallel Repair Workers (Disjoint Ownership)

### Repair Worker A (`032-292` seam: B4, B5, B6)
- **Shape:** repair.
- **Owned files:** `rust/crates/squeal-remote/src/ssh/**`, `src/commands_there.rs`, `tests/remote/ssh.rs`, `tests/remote/ssh/**`.
- **Sibling-owned files to leave strictly alone:** `src/provider.rs`, `src/settings/**`, `src/pools.rs`, `src/registry/**`, `src/lease/**`, `src/prune_unused.rs`, `tests/remote/settings*`, `tests/remote/registry*`.
- **Required fixes:**
  - **B4 (`src/commands_there.rs`):** Carry `JsString` through normalized globs, routes, command names, and version args from `squeal_policy::LoadedPolicy` so a lone-surrogate glob (e.g. `"\ud800"`) never causes `command_needs` to return `None` or lose unrelated global `*` requirements. Add the exact `{"*":["git"],"\ud800":["node"]}` policy-to-probe & reload regression test.
  - **B5 (`src/ssh/run.rs`, `src/ssh/look.rs`, `src/commands_there.rs`):** Preserve the exact 4000-UTF-16-unit stderr tail as `JsString` / UTF-16 units through trimming, first-line selection, version facts, comparison, and quoting (never `from_utf16_lossy` turning a split low surrogate `0xDE42` into `U+FFFD`). Add the exact `🙂` + 3999 `'a'` vs `` + 3999 `'a'` refusal test.
  - **B6 (`src/ssh/run.rs`):** Include the selected executable path and operation (`spawn <path> ...`) in SSH spawn failure messages while retaining the OS cause; verify both default and override `target.ssh` diagnostics at `ssh_failure`.
- **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass under both normal and symlinked `TMPDIR`.
- **Role:** Use `/worker`.

### Repair Worker B (`032-291` & `032-293` seam: B1, B2, B3, B7, S1, S2, S3)
- **Shape:** repair.
- **Owned files:** `rust/crates/squeal-remote/src/provider.rs`, `src/settings/**`, `src/pools.rs`, `src/registry/**`, `src/lease/**`, `src/prune_unused.rs`, `tests/remote/settings.rs`, `tests/remote/settings/**`, `tests/remote/registry.rs`, `tests/remote/registry/**`.
- **Sibling-owned files to leave strictly alone:** `src/ssh/**`, `src/commands_there.rs`, `tests/remote/ssh.rs`, `tests/remote/ssh/**`.
- **Required fixes:**
  - **B1 (`src/provider.rs`, `src/registry/{store,record,verified}.rs`, `src/lease/**`):** Use JS numeric values (`f64` / exact numeric value, not lexical `Value::Int` variant only) for `v`, `createdAt`, `lastUsedAt`, `detachedAt`, `leaseSeenAt`, and verified `at`, comparing fractional times without truncating while preserving exact integer formatting where original JSON was integer. Preserve all v1 identities and nested string fields losslessly as UTF-16 `JsString` (including `template`, `places.tree`, `worktreeId`, `id`, `pool`, etc.) so valid rows with `createdAt: 1e1`, `leaseSeenAt: 10.0`/`10.5`, `v: 1.0`, or `template: "\ud800"` are never dropped/hidden in `opaque` or overwritten, and participate in locked slot/lease decisions. Add the exact B1 claim matrix and no-op rewrite byte comparison against Node.
  - **B2 (`src/settings/load.rs`, `src/pools.rs`):** Resolve lexical `.` / `..` segments BEFORE filesystem `canonicalize` (matching Node `realpathSync` on `a/j/..` where `a/j -> ../b/x` resolves to `a`, not `b`). Keep exact UTF-16 `JsString` keys for lanes and stacks (including raw URL keys) so `/tmp/foo\ud800` never aliases `/tmp/foo`. Test both neighboring symlink roots and distinct surrogate vs replacement keys, overwrite order, and URL fallback.
  - **B3 (`src/settings/providers/url.rs`, `agent37.rs`, `proxmox.rs`):** Match Node / WHATWG `new URL()` host validation without adding new crates: reject forbidden/mapped host characters (e.g. U+FF0F `／`, disallowed non-ASCII IDNA / forbidden domain code points) and separate IPv4 numeric syntax from overflow (so `https://pve.0x10000000000000000` rejects as an invalid host rather than falling through as a normal domain label). Add live Node differential reference vectors for API and proxy callers, including accepted international names.
  - **B7 (`src/registry/sweep.rs`):** Continue to individual claims after a non-abort preliminary edit failure (e.g. read-only mode `0500` state directory returns `gone: 1`, `slots: 1` only for committed removals — wait: check exact TS `prune.ts:160-186,275-305,340` behavior on read-only state dir and match it! Report only committed slot removals and record per-target `not claimed` failures). Give provider release a cancellable completion boundary so abort stops waiting even if the provider callback hangs until after prune returns, no further target starts, and late completion cannot forget the claim. Test a gated release opened only AFTER observing the abort result, then verify the next prune finishes the claim.
  - **S1 (`tests/remote/settings/boundaries.rs`):** Preserve token boundaries in `violations` so `use super::proxmox as other;` and `use crate::settings::providers::{proxmox as p, provider_of};` are caught; add aliased and grouped negative controls.
  - **S2 (`src/registry/lock.rs`):** Keep the live-holder fence for legacy PID-only locks, distinguish unverifiable ownership in timeout diagnostics, and document recovery.
  - **S3 (`src/lease/evicted.rs`):** Bound eviction fan-out (e.g. bounded concurrency / worker pool instead of unbounded thread-per-victim), handle spawn failure cleanly, respect the shared exit deadline before starting new victims, and test a large queue with a short deadline and blocked release leaving unfinished claims for prune.
- **Done when:** `cd rust && ~/.cargo/bin/cargo fmt --check && ~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-remote --all-targets -- -D warnings && ~/.cargo/bin/cargo test --locked -j 2 -p squeal-remote --test remote` pass under both normal and symlinked `TMPDIR`.
- **Role:** Use `/worker`.
