# Wave 11c: Confirmed Cutover UX, Opt-In Beta Pre-Release & Zero-Rerun Legacy Adoption

- **Rows:** `032-346` (Rust `squeal update` confirmed cutover, launcher/harness switch, beta & rollback + first-registration TS legacy witness adoption) and `032-347` (`install.sh` confirmed cutover, opt-in tag-pinned `--prerelease` beta across all 5 harnesses, rollback, `--uninstall`, and isolated E2E proofs).
- **Base:** landed Wave 11b `7f8905587d2d6295d3c448012820dc1b7a01973c`.
- **Frozen boundaries:**
  - `package.json` (`0.1.812`), `install.sh`'s stable `SQUEAL_VERSION=0.1.812`, `plugins/*/dist/`, SQLite v1 schemas, `KEY_FORMAT_VERSION`, and JS runner-host protocol remain unchanged.
  - Pure-Rust deps (`unsafe_code = "deny"`, zero `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, `hyper`).
  - Zero live user store or harness directory writes (`~/.claude`, `~/.codex`, `~/.pi`, `~/.gemini`, `~/.local/bin`, `~/.local/share/squeal`, `~/.local/state/squeal`).
  - Zero GitHub release publication, `hearsay-tools/marketplace` writes, or Wave 12 TS deletion.

## Tracks & Disjoint Ownership

1. **TS -> Rust Zero-Rerun Legacy Result Witness Adoption (`rust/crates/squeal-daemon/src/{results/legacy.rs,results/mod.rs,results/NOTES.md,journal/mod.rs}`, `rust/crates/squeal-daemon/tests/results/{legacy.rs,cutover.rs}`):**
   - Strictly gated on absent `dev.ledger.<wt>.stamp` AND absent `dev.results.["<wt>",...` rows during `Journal::start` registration (so all existing `032-64`/`warm.rs` deleted/corrupted witness security invariants remain untouched).
   - Verifies 1-to-1 correspondence across `test_file_keys`, `known_states` (`validity='current'`, non-unknown, no pending phase), `results` (single `run_id`/`worktree_id`/`revision`/`commit_sha`/`dirty`/`recorded_at`), `failure_texts`, and `runs` before sealing canonical `dev.results.*` witnesses and `failure-keys:<wt>` / `failure-producers:<wt>` metadata.
   - Proven live on both Node `v26.13.0` and `v22.19.0`: TS `node:test` pass + fail -> stop -> Rust daemon start preserves execution counters `1/1 -> 1/1` with failure summary intact, and editing only the passing file runs only the passing file (`2/1`).

2. **Row `032-346` — Rust `squeal update` (`rust/crates/squeal-cli/src/{main.rs,help/runtime.txt,update/**}`, `rust/crates/squeal-cli/tests/{cli.rs,update/**,remote/pools/help.rs}`):**
   - Subcommand `squeal update [--yes] [--version <tag>] [--prerelease] [--check] [--rollback] [--source <url-or-dir>]`.
   - Process census across active TS daemons, TS store processes, and native clone daemons; `--check` read-only report.
   - Explicit confirmation gate (`--yes` or interactive TTY `[y/N]`; piped stdin refused, decline exits non-zero leaving TS daemons and launcher untouched).
   - Strict bundle verification (pinned platform/tag/version, SHA-256 + size + closed 47-entry schema-1 inventory) BEFORE stopping writers; bounded pinned drain + `PRAGMA wal_checkpoint(TRUNCATE)`; atomic `versions/<version>` + `current` symlink + launcher/harness backups; rollback restores original TS launcher/harness bytes cleanly; `--prerelease` pins explicit beta tag `squeal--v0.2.0-beta.1` (never `/releases/latest` or `marketplace`).

3. **Row `032-347` — `install.sh` Confirmed Cutover, Opt-In Beta & Isolated E2E (`install.sh`, `test/cli/install-sh-rust.test.ts`, `test/cli/update-cutover.test.ts`, `test/version-sensitive.txt`):**
   - Keeps stable TS `0.1.812` default path and all existing `test/cli/install*.test.ts` green.
   - Adds `--native`, `--prerelease` (pinned `squeal--v0.2.0-beta.1` opt-in), `--version <tag>`, `--release-source <url-or-dir>`, `--yes`/`-y`, `--rollback`, and native `--uninstall` cleanup.
   - Verifies archive + descriptor + closed schema-1 inventory before stopping writers; detects TS/Rust writers across linked worktrees and requires explicit confirmation; switches all 5 harnesses (Claude Code, Codex, Antigravity, Pi, OpenCode via PR #367 direct config editing of `opencode.json`/`opencode.jsonc`/`config.json`).
   - Isolated E2E proofs (`test/cli/install-sh-rust.test.ts` and `test/cli/update-cutover.test.ts`) verify fresh install, tamper rejection, all 5 harnesses, confirmed cutover decline + `--yes`, live native `start` + `status --wait` zero re-runs, confirmed rollback + TS zero re-runs, and `--uninstall` cleanup on both Node `v26.13.0` and `v22.19.0`.
