PASS d41844ece41e1e0e542a251254e13169b60e3827

## Original review: `db92c5b324`

- Read the full Rust diff from `b9340c7832` through this landing of betas 122–137; no proven step 6d blocker.
- Compared with `17897e4c3c`: all of `rust/` and `src/` match after substituting beta.104 for beta.137 in six files (main’s `update --prerelease` and Antigravity pins and tests).
- Node 26.13.0, `pnpm install --frozen-lockfile` and `pnpm run build` reproduced both plugin trees exactly (candidate `47872a89dc`, beta `19f186a1c6`); only version stamps and the 0.1.812 build’s omission of `enableOnlyYarn` differ.
- Candidate `pnpm run lint`: 3 warnings, 2 infos; `pnpm run typecheck` and `cargo build --locked -p squeal-cli` passed; packaged CLI and running daemon SHA-256 both `54b18e8a6121e5d5e46db6abeb527a640649d0b27afc7d92336068d3ad212f72`.
- Fresh Git project, two worktrees: broke and fixed Vitest via setup, node:test and pytest directly in each; `status --wait` saw 3 failures, still 3 after stop/start, then 0 in each.
- Session isolation × first-part confirmation (895/715): two simultaneous Codex sessions on one tree and a child on the other each heard 3 failures and 3 fixes exactly once, across concurrent Stop hooks; no cross-tree news.
- Saving finished files × paced waits (739/642): two `run::stopped` and two `status_wait::looks` cases kept finished results, rejected an intervening edit and ended the wait without a verdict on daemon replacement.
- Stable proof adoption × rollback (714/786): `update --yes` stopped both 0.1.812 daemons; `update --rollback --yes` restored the launcher byte for byte, same store inode, SQLite `quick_check` ok; stable caught a new node:test failure and fix.
- `cargo test --locked` with fixtures configured: 5 CLI cases including rollback with two waiting stable daemons and 6 daemon cases (paired hooks, concurrent first Stops, interrupted cleaner read) passed.
- `squeal status --wait 60000` for this note: unknown (remote dormant); exact-head CI and Rust in progress, Rust parity, Rust release bundles and Private material passed.

## 2026-12-26: stable daemon fixture

- Only `rust/crates/squeal-cli/tests/lifecycle/stable_alive.rs` changed from `db92c5b324`: the older daemon advertises 0.1.811 and now compares step-down requests against its own ping version, removing `aab7e554bd`’s hard-coded 0.1.812 threshold.
- Linux `cargo test --locked -p squeal-cli --test cli lifecycle::stable_alive -- --include-ignored --test-threads=1`: the same four failures as CI on `db92c5b324` and again on `aab7e554bd`; 6/6 passed on `d41844ece4` at 0.1.812 and 6/6 with only `package.json` stamped 0.2.0-beta.137 (`--version` checked).
- The three plain CLI binaries were byte-identical. With the released 0.1.812 daemon ready, the plain CLI’s SessionStart said “is not older” and `start` said “daemon alive”; the PID and start time stayed the same. Equal versions correctly skip handoff.
- Node 26.13.0: `pnpm install --frozen-lockfile`, `pnpm run lint` (3 warnings, 2 infos), `pnpm run typecheck` and `pnpm run build` passed with a clean tree.
- `squeal status --wait 60000` for this note: unknown (remote dormant). At `d41844ece4`, Private material passed; Rust, Rust parity and Rust release bundles in progress; no CI workflow listed.
