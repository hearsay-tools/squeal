# Wave 10a: Kit K1-K10 Harness, Real Rust Fixes & Public CLI Parity

Spec: `docs/specifications/032-rust-core/spec.md` (D6, D8, D12 Wave 10, D14, D15), `docs/specifications/032-rust-core/status.md`, `docs/board/active/032-rust-core.md`, `docs/specifications/032-rust-core/research/wave-10-kit-survey.md`.
Board rows: `032-304`, `032-305`, `032-306`, `032-307`, `032-308`, `032-309`.

## Hard Invariants

1. **Zero TypeScript `src/` or `plugins/*/dist/` edits** (D3, D13).
2. **Zero live user store writes** (D8). All scratch stores live in isolated temp directories.
3. **Zero new top-level `tests/*.rs` binaries** (consolidate into existing crate integration binaries: `squeal-engine/tests/assembly.rs`, `squeal-daemon/tests/store_and_engine.rs`).
4. **Zero new third-party crates** in `Cargo.lock` for Slice 10a; keep pure-Rust TLS (`rustls` only), `unsafe_code = "deny"`, and `squeal-cli` decoupled from `squeal-daemon`/`squeal-engine` (D2).
5. **No blanket gaps or loosened assertions** (D15): K1-K10 must achieve 66 PASS + 3 KNOWN (only Vitest's documented 011 C12 gaps on K4, K5, K10) per Node version; CLI parity must have zero unexpected gaps beyond `test/contracts/binary-gaps.ts` Wave 11 (`COMMAND_PATH_GAPS`) and Wave 12 (D8 older stores) entries.
6. **Shared host discipline:** use `~/.cargo/bin/cargo` (`1.100.1`, `-j 2`), run only targeted tests (never full Vitest suite), and test under both Node 22.19.0 and 26.13.0 where Node/runner behavior is involved. Never commit absolute home paths (write `~`), no em-dashes in docs.

## Sub-batch 10a-1 (4 parallel Codex `gpt-6.3-astra` `high` workers, disjoint ownership)

### Row `032-304`: Export kit plans and shared assertion/verdict bridge (`test/kit/`)
- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Split fixture rendering, per-form plan export, and shared reach/outcome assertion scoring from TS adapter construction under `test/kit/`, so a Rust journal driver (`032-308`) can execute the exact same 69 forms and score its ordered facts through the exact same `verdictOf`/`accepted` logic with zero runner names in `driver.ts`.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-kit-survey.md`, `test/kit/driver.ts`, `test/kit/steps.ts`, `test/kit/worktrees.ts`, `test/kit/verdicts.ts`, `test/kit/driver.test.ts`, `test/runners/boundaries.test.ts`, `test/kit/packs/{vitest,node-test,jest,pytest}.ts`, `test/kit/scenarios/{index,types,k1..k10}.ts`.
- **Starting seam:** Create `test/kit/plan.ts` (plan schema + exporter for all 69 forms: form ID, pack name, variant, scenario, project files, links/env/policy including `observe.runtimeInputs: true` and unrelated lint/coverage off, ordered steps, module write bytes, companion removals, expected outcomes, cut cause, known gap) and a small CLI entry script `test/kit/export-plans.ts` (invoked via `pnpm exec tsx test/kit/export-plans.ts --export <out.json>` and `--judge <facts.json>`), plus shared assertion helpers extracted from `test/kit/steps.ts` so both TS `driver.ts` and Rust facts run identical reach/lacks/holds/direct/outcome checks.
- **Owned files:** `test/kit/**` ONLY.
- **Do not touch:** `src/**`, `rust/**`, `test/contracts/**`, `plugins/**`.
- **Done when:**
  - `test/kit/export-plans.ts` exports all 69 forms (`12 Vitest + 13 node-test + 2x11 Jest 29/30 + 2x11 pytest 3.10/3.13`) deterministically with every module write, companion removal, ignored link/env requirement, and `known` gap metadata.
  - `--judge` scores ordered per-step facts through the shared assertion logic and `verdictOf`/`accepted`, failing on missing forms, extra assertions, unexpected passes, or unlisted failures.
  - Unit tests in `test/kit/plan.test.ts` pin all 69 form IDs, variants, cut causes, marker/outcome/reach/direct rules, and `KNOWN`/`UNEXPECTED PASS` verdicts.
  - `pnpm run lint`, `pnpm run typecheck`, `pnpm exec vitest run test/kit/driver.test.ts test/kit/plan.test.ts test/runners/boundaries.test.ts` pass on both Node 26.13.0 and Node 22.19.0.

### Row `032-305`: Cause-aware cancellation for K8 (`squeal-wire`, `squeal-engine`)
- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Thread `CancelCause` through `squeal-engine` flights and `squeal-wire` runner calls without changing wire protocol version/methods so Vitest (`signal` + reason), Jest (`stop`), node-test (`stop`), and native pytest all honor K8 cancellation promptly and cleanly.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-kit-survey.md` (Section 2 K8), `rust/crates/squeal-wire/src/runner/run.rs`, `rust/crates/squeal-engine/src/assembly/run.rs`, `rust/crates/squeal-engine/src/assembly/run/flight.rs`, `rust/crates/squeal-engine/src/assembly/host/mod.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`, `src/core/runner-host/host.ts:340-390`, `src/runners/vitest/{adapter.ts,run.ts}`, `src/runners/jest/adapter.ts`, `src/runners/node-test/adapter-project.ts`.
- **Starting seam:** `rust/crates/squeal-wire/src/runner/run.rs` (expose cause-aware cancel helper sending `signal` + reason, or both `stop` and `signal("stop")` for `stop`, matching `test/kit/steps.ts` and `host.ts`), then `rust/crates/squeal-engine/src/assembly/run/flight.rs` & `run.rs` & `host/{mod,routed/local}.rs` to thread `CancelCause` (`Stop`, `StepDown(reason)`, etc.), bound delivery, drain terminal evidence before force-kill, and distinguish a real cut from host loss.
- **Owned files:**
  - `rust/crates/squeal-wire/src/runner/run.rs` (and wire unit tests in `squeal-wire`)
  - `rust/crates/squeal-engine/src/assembly/run/**`
  - `rust/crates/squeal-engine/src/assembly/run.rs`
  - `rust/crates/squeal-engine/src/assembly/host/mod.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`
  - `rust/crates/squeal-engine/tests/assembly/cancel.rs` (wired as a submodule in `rust/crates/squeal-engine/tests/assembly.rs`, NO new top-level `tests/*.rs` binary)
- **Do not touch:** `rust/crates/squeal-engine/src/assembly/host/{graph.py,graph.rs,python.rs}`, `test/kit/**`, `test/contracts/**`, `src/**`.
- **Done when:**
  - Existing wire and engine tests pass (`~/.cargo/bin/cargo test --locked -j 2 -p squeal-wire` and `-p squeal-engine --test assembly`).
  - Ignored live tests in `tests/assembly/cancel.rs` prove K8 cancellation against the real committed bundle (`plugins/claude-code/dist/cli/squeal.mjs`) for Vitest (`stop`, `step-down`, and `it.fails` `step-down` with throwing aborted `afterEach`), node-test (`stop`), Jest (`stop`), and native pytest (`stop`): held marker observed, cancel sent promptly, run terminates cleanly with incomplete file (`unknown`, not partial pass / file-error / host crash), and subsequent run after replacement passes.
  - Verified on both Node 22.19.0 and 26.13.0 (`SQUEAL_NODE`), `cargo fmt --check`, and `cargo clippy --locked --all-targets -- -D warnings` on touched crates.

### Row `032-306`: Pytest `graph.py` K3 syntax containment and dynamic-import handling
- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Contain Python `SyntaxError` per file inside `squeal-engine/src/assembly/host/graph.py` so a broken imported module (K3) does not abort whole-project graph discovery and K3 runs, reports `file-error`, and recovers on repair; preserve conservative incomplete-graph publication guards on K4/K5/K10 dynamic imports while keeping raw runner outcomes and observed-input growth intact.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-kit-survey.md` (Section 2 pytest), `rust/crates/squeal-engine/src/assembly/host/graph.py`, `rust/crates/squeal-engine/src/assembly/host/graph.rs`, `rust/crates/squeal-engine/src/assembly/host/python.rs`, `rust/crates/squeal-engine/tests/assembly/proof/graph.rs`, `src/runners/pytest/` (import graph / syntax error handling in TS for parity).
- **Starting seam:** `rust/crates/squeal-engine/src/assembly/host/graph.py` (catch `SyntaxError` / per-file parse failures during AST walk, record the unparsed file in the graph's incomplete/parse-error metadata and keep scanning sibling files instead of exiting 1, matching TS's pytest graph behavior), then `graph.rs` and `python.rs` so K3 test files stay runnable and recover cleanly when fixed while K4/K5/K10 dynamic imports keep conservative incomplete-graph guards without breaking raw run reporting or observed-input learning.
- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/host/graph.py`
  - `rust/crates/squeal-engine/src/assembly/host/graph.rs`
  - `rust/crates/squeal-engine/src/assembly/host/python.rs`
  - `rust/crates/squeal-engine/tests/assembly/proof/graph.rs`
  - `rust/crates/squeal-engine/tests/assembly/python.rs`
- **Do not touch:** `rust/crates/squeal-engine/src/assembly/run*`, `rust/crates/squeal-engine/src/assembly/host/{mod,routed/local}.rs`, `test/kit/**`, `test/contracts/**`, `src/**`.
- **Done when:**
  - K3 syntax-broken `leaf.py` returns a valid per-file incomplete graph (exit 0 from `graph.py`), allows `test_loads.py` to execute and report `file-error`, and recovers cleanly to `pass` + complete graph when `leaf.py` is repaired.
  - K4/K5/K10 dynamic `import_module` keeps conservative publication guards (never falsely marking unverified dynamic imports complete before observation) while allowing raw test runs and observed-input growth to proceed.
  - Existing `tests/assembly/proof/graph.rs` and `tests/assembly/python.rs` pass (including new K3/K4/K5/K9/K10 tests), `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`.

### Row `032-309` (Part 1 — `032-309a`): Public `SQUEAL_BIN` CLI parity hardening (`test/contracts/cli/`)
- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Expand `test/contracts/cli/` to cover every implemented `squeal-cli` command surface currently missing direct parity cases (`--version`/`-v`, `impact`/`reach`, `ps --json`/`--locks`, `pools`/`remote` list/prune, `ci` subcommands where read-only/independent-clone safe), confirming zero unexpected gaps beyond `test/contracts/binary-gaps.ts`'s Wave 11 (`COMMAND_PATH_GAPS`) and Wave 12 (D8 older stores) lists.
- **Read:** `docs/specifications/032-rust-core/research/wave-10-kit-survey.md` (Sections 3-4), `test/contracts/binary-gaps.ts`, `test/contracts/cli/cli.parity.test.ts`, `rust/crates/squeal-cli/src/main.rs`, `test/helpers/squeal-bin.ts`.
- **Starting seam:** Inspect `test/contracts/cli/` to see what cases already exist (`status`, `code`, `checks`, `ci export`), then add clean, deterministic parity cases (using isolated scratch clones / independent copies for any command that writes output files) for `--version`, `-v`, `impact --json`, `reach --json`, `ps --json` / `ps --locks --json` (where deterministic), `pools list --json`, `remote list --json`, `pools prune --dry-run`, `ci proof` / `ci select` (read-only). Fix any real parity bug only if it is in `test/contracts/cli/` harness setup; if a real `squeal-cli` bug is found, report it clearly in the summary (do not edit `rust/` in this worker).
- **Owned files:** `test/contracts/cli/**` ONLY.
- **Do not touch:** `rust/**`, `src/**`, `test/kit/**`, `test/contracts/binary-gaps.ts` (unless a documented gap closes, which requires zero new gaps).
- **Done when:**
  - `SQUEAL_BIN="$PWD/rust/target/debug/squeal" pnpm exec vitest run test/contracts/cli/` passes with 0 FAIL and 0 UNEXPECTED PASS on both Node 26.13.0 and Node 22.19.0 (build `squeal-cli` first with `~/.cargo/bin/cargo build --locked -j 2 -p squeal-cli`).
  - `SQUEAL_BIN_KIND=typescript` wrapper check also passes if exercised.
  - `pnpm run lint` and `pnpm run typecheck` pass.

## Sub-batch 10a-2 (dispatched immediately after 10a-1 merges)
- **`032-307`:** Engine kit observer, `Work.forced` fresh dispatch, K6/K7/K10 direct-mark wiring (`squeal-scheduler`, `squeal-engine`).
- **`032-308`:** Consolidated Rust Kit K1-K10 journal runner inside `squeal-daemon/tests/store_and_engine.rs` executing all 69 forms across all 4 packs on both Node 22.19 and 26.13 (66 PASS + 3 KNOWN).
- **`032-309b`:** `.github/workflows/rust-parity.yml` CI matrix update (Python 3.10/3.13 via `uv`, Jest 29/30, dedicated 69-form Rust kit step on Node 22.19 and 26.13).
