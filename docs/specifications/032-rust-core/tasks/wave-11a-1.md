# Wave 11a-1: Store-Backed CLI Commands, Text `ps`, `export`/`import`, `init`/`setup`, and Command-Path Cutover

Read before touching code: `AGENTS.md`, `docs/vision.md`, `docs/styleguide.md`, `docs/decisions/0006-rust-core-rewrite.md`, `docs/specifications/032-rust-core/spec.md` (D1, D3, D7, D8, D9, D12 Wave 11, D15).

Hard constraints for every row in Wave 11a-1:
- Keep `unsafe_code = "deny"` and pure-Rust `rustls` (zero `openssl-sys` / `native-tls`).
- Zero new third-party crates in `rust/Cargo.lock` unless strictly justified; prefer existing workspace crates (`squeal-store`, `squeal-status`, `squeal-code`, `squeal-text`, `squeal-ps`, `squeal-ci`, `squeal-policy`, `squeal-json`, `squeal-zone`, `squeal-presence`, `squeal-exec`, `squeal-worktree`, `squeal-hosts`).
- Zero edits to TypeScript `src/` or `plugins/*/dist/`. Zero writes to live user stores or harness directories (`~/.claude`, `~/.codex`, `~/.pi`, `~/.gemini`, `~/.local/bin`, `~/.local/share/squeal`, `~/.local/state/squeal`) during tests — use `tempfile::tempdir()` only.
- Do NOT add new top-level `tests/*.rs` binaries to `squeal-cli`; add test modules under `rust/crates/squeal-cli/tests/<dir>/` wired via `rust/crates/squeal-cli/tests/cli.rs` (coordinator integrates `tests/cli.rs` and `src/main.rs` cleanly).
- Apply D15 pragmatic parity: exact parity on machine output (`--json` via `squeal-json` D9), exit codes, ordering, provenance, warnings, actions, and side effects; document any minor prose difference.
- Verify with `~/.cargo/bin/cargo fmt --check`, `~/.cargo/bin/cargo clippy --locked -p squeal-cli --all-targets -- -D warnings`, and targeted `~/.cargo/bin/cargo test --locked ...` plus `SQUEAL_BIN` CLI parity tests on Node 26.13.0 and Node 22.19.0. Do NOT run the full Vitest suite.

---

## Row 032-334: Store-backed CLI read commands (`why`, `failures`, `lint`, `code <path>`)

- **Outcome:** Port `squeal why`, `squeal failures`, `squeal lint`, and path-filtered `squeal code <path>...` into `squeal-cli` with machine/text parity and exit codes matching TypeScript.
- **Shape:** slice.
- **Spec & TS references:** `src/core/status/why.ts`, `src/core/status/format-why.ts`, `src/cli/failures.ts`, `src/cli/lint.ts`, `src/cli/lint-report.ts`, `src/cli/lint-disk.ts`, `src/cli/code.ts`, `src/cli/code-report.ts`, `src/cli/main.ts` (`why`, `failures`, `lint`, `code`).
- **Starting seam:** Inspect `rust/crates/squeal-cli/src/code.rs` and `rust/crates/squeal-code/src/report.rs` to see how pathless `code` currently reads `code.sqlite`/`store.sqlite` and formats JSON/text, then implement `code <path>...` filtering and add `src/why.rs`, `src/failures.rs`, and `src/lint.rs`.
- **Owns:** `rust/crates/squeal-cli/src/why.rs` (or `why/`), `rust/crates/squeal-cli/src/failures.rs` (or `failures/`), `rust/crates/squeal-cli/src/lint.rs` (or `lint/`), `rust/crates/squeal-cli/src/code.rs`, `rust/crates/squeal-code/src/**` (if path-filtering helper belongs in `squeal-code`), `rust/crates/squeal-cli/tests/store_commands/**`. Minimal 1-line module hook in `rust/crates/squeal-cli/src/main.rs` and `tests/cli.rs` (avoid touching `ps`, `transfer`, `help`, `init`, `setup`).
- **Leave alone (sibling-owned):** `rust/crates/squeal-ps/**`, `rust/crates/squeal-status/**`, `rust/crates/squeal-cli/src/{ps.rs,transfer.rs,help/**,init/**,setup/**}`, `test/contracts/binary-gaps.ts`.
- **Done when:**
  - `squeal why <check> [--include-logs] [--json]` prints check history, provenance, run log path, and `--include-logs` lines matching `src/core/status/why.ts` + `format-why.ts` (exit 0 found, 1 missing/ambiguous/unavailable, 2 usage).
  - `squeal failures [<path>...] [--check <text>]... [--error <text>]... [--per-check] [--limit <n>|all] [--all-worktrees] [--since <duration>] [--json]` matches `src/cli/failures.ts` (newest first, filtering, truncation, JSON shape, exit codes).
  - `squeal lint [<path>...] [--changed] [--json]` matches `src/cli/lint.ts` + `lint-report.ts` + `lint-disk.ts` (reading `lint.sqlite` + `store.sqlite`, `--changed` session scope, path filtering, why-no-findings, JSON/text, exit codes).
  - `squeal code <path>... [--changed | --told] [--json]` lists every function in those files/directories (plus uncounted files/reasons), matching `src/cli/code.ts` + `code-report.ts` (leaving `--base <ref>` returning exit 2 for Wave 11a-4 row `032-342`).
  - Existing `test/contracts/cli/` parity suite remains 100% green (`SQUEAL_BIN=.../squeal`) on Node 26.13.0 and 22.19.0, and new Rust integration tests in `tests/store_commands/` verify all 4 commands against real TS-created or fixture stores (including `--json`, edge cases, usage errors, and exit codes).
- **Role:** Use `/worker`.

---

## Row 032-335: Text `ps`, `export`/`import`, per-command `--help`, and Wave 11 command-path cutover

- **Outcome:** Add text `squeal ps` rendering, `squeal export`/`import`, complete per-command `<cmd> --help` / `-h` dispatch, and finalize the Wave 11 native command-path behavior in `squeal-status`.
- **Shape:** slice.
- **Spec & TS references:** `src/cli/ps.ts`, `src/core/ps/render.ts` (and `src/core/ps/**`), `src/cli/export.ts`, `src/cli/import.ts`, `src/cli/import-daemon.ts`, `src/cli/main.ts` (`HELP`, `commandHelp`, `HELP_OF`, `MORE_USAGE`), `src/cli/status-command.ts`, `rust/crates/squeal-status/src/harness.rs`, `test/contracts/binary-gaps.ts`.
- **Starting seam:** Inspect `rust/crates/squeal-ps/src/command/` and `rust/crates/squeal-cli/src/ps.rs` (currently rejects text `ps` without `--json` or `--locks`) and `rust/crates/squeal-ci/src/transfer/` (already implements export/import transfer codec & store logic).
- **Owns:** `rust/crates/squeal-ps/src/**`, `rust/crates/squeal-cli/src/ps.rs`, `rust/crates/squeal-cli/src/transfer.rs` (or `transfer/`), `rust/crates/squeal-cli/src/help/**`, `rust/crates/squeal-status/src/harness.rs`, `rust/crates/squeal-cli/tests/{ps,transfer}/**`. Minimal dispatch hook in `rust/crates/squeal-cli/src/main.rs` and `tests/cli.rs` (avoid touching `why`, `failures`, `lint`, `code`, `init`, `setup`).
- **Leave alone (sibling-owned):** `rust/crates/squeal-code/**`, `rust/crates/squeal-cli/src/{why,failures,lint,code.rs,init/**,setup/**}`. Do not edit `src/` TS files.
- **Done when:**
  - `squeal ps [--repo] [--full] [--locks]` (text mode, without `--json`) renders the `PsModel` matching `src/core/ps/render.ts` (including flags, commands to end rogue processes, totals, `--locks` table, exit 0 clean / 1 flagged / 2 usage / 3 unsupported platform). Keep `ps --json` byte-identical.
  - `squeal export [--out <file>]` and `squeal import <file> [--dry-run]` match `src/cli/export.ts` and `src/cli/import.ts` (reusing `squeal-ci` transfer/codec primitives; `--dry-run` writes nothing; writes to isolated store in tests and skips live daemon notify gracefully when no daemon answers).
  - Every command in `HELP` answers `squeal <cmd> --help` / `-h` (and `reach`/`remote` aliases print `impact`/`pools` help, `setup --help` appends `SETUP_USAGE`, `--` stops help scan as in `src/cli/main.ts`), and unknown commands exit 2 with `squeal: unknown command "<cmd>"` + help.
  - Native command-path resolution in `rust/crates/squeal-status/src/harness.rs` handles native plugin roots (`PLUGIN_DATA/bin/squeal`, then `PLUGIN_ROOT/bin/squeal` when present, else `PLUGIN_ROOT/dist/cli/squeal.mjs` for legacy TS plugins, else self `exe`), with unit tests covering all 4 harnesses (Codex, Pi, OpenCode, Antigravity) and a note in `squeal-status/NOTES.md` documenting why `COMMAND_PATH_GAPS` in `test/contracts/binary-gaps.ts` reflects TS-source vs standalone-binary self-path (do not loosen parity comparators).
  - Cargo tests and `SQUEAL_BIN` `test/contracts/cli/` pass on Node 26.13.0 and 22.19.0.
- **Role:** Use `/worker`.

---

## Row 032-336: Native `init` and `setup` commands

- **Outcome:** Port `squeal init` and `squeal setup` (`--plan`, `--check`, `--yes`, interactive/choice flags) into `squeal-cli` with zero live harness writes in tests.
- **Shape:** slice.
- **Spec & TS references:** `src/cli/init.ts`, `src/cli/init-config.ts`, `src/cli/codex/trust.ts`, `src/cli/setup/**` (`command.ts`, `plan.ts`, `repo.ts`, `gates.ts`, `harnesses.ts`, `build-outputs.ts`, etc.).
- **Starting seam:** Inspect `src/cli/init.ts` and `src/cli/setup/command.ts` to map flags, JSON shapes (`--plan --json`, `--check --json`), exit codes, and file mutations (`squeal.config.json`, `.claude/settings.json`, instruction file Squeal blocks, gate lines, slow groups, inputs).
- **Owns:** `rust/crates/squeal-cli/src/init/**`, `rust/crates/squeal-cli/src/setup/**`, `rust/crates/squeal-cli/tests/setup/**`. Minimal dispatch hook in `rust/crates/squeal-cli/src/main.rs` and `tests/cli.rs` (avoid touching `why`, `failures`, `lint`, `code`, `ps`, `transfer`, `help`).
- **Leave alone (sibling-owned):** `rust/crates/squeal-code/**`, `rust/crates/squeal-ps/**`, `rust/crates/squeal-status/**`, `rust/crates/squeal-cli/src/{why,failures,lint,code.rs,ps.rs,transfer.rs,help/**}`.
- **Done when:**
  - `squeal init` supports default Claude Code setup (`squeal.config.json` + `.claude/settings.json`), `--harness codex` (`--print-launcher-config`, `--trust [--yes]`), `--harness antigravity`, and setup choice flags (`--block`, `--gate`, `--slow`, `--input`), never writing under real `~/.claude`, `~/.codex`, or `~/.gemini` unless env-overridden (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`, `HOME`).
  - `squeal setup --plan [--json]`, `squeal setup --check [--json]` (exit 1 when outdated, 0 when current), and `squeal setup [--yes] [<choice flags>]` detect harnesses, runners, instruction files, Squeal blocks, gate lines, slow groups and inputs, apply choices cleanly, and skip/stub `warmup` cleanly if the daemon is not wired yet (returning a clean hook point for Wave 11a-3 `warmup`).
  - Integration tests in `tests/setup/` verify `init` and `setup` (including `--plan --json`, `--check`, `--yes`, Codex `--print-launcher-config`, Antigravity, idempotence, and usage errors) purely inside `tempfile::tempdir()` with isolated `HOME`/`CLAUDE_CONFIG_DIR`/`CODEX_HOME`.
  - Cargo tests and `SQUEAL_BIN` `test/contracts/cli/` pass on Node 26.13.0 and 22.19.0.
- **Role:** Use `/worker`.
