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

## Sub-batch 10a-2 (2 parallel Codex `gpt-6.3-astra` `high` workers, disjoint ownership)

### Row `032-307`: Engine kit observer, forced fresh dispatch, K6/K7 and K10 direct marks
- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Expose the exact bounded kit observation and forced-fresh-dispatch API on `squeal-engine` and `squeal-scheduler` needed by `032-308` to execute all 69 forms of `test/kit/export-plans.ts` (`test/kit/facts.ts`) without synthesizing edits, results, or inputs, and prove lockless K6 package lookup, same-stat K7 content-hash invalidation, and persisted `observedDirect.` K10 direct marks.
- **Read:**
  - `test/kit/export-plans.ts`, `test/kit/facts.ts`, `test/kit/assertions.ts`, `test/kit/plan.ts` (read the EXACT JSON fact fields required by `--judge`!).
  - `docs/specifications/032-rust-core/research/wave-10-kit-survey.md` (Section 2: Observation & force, K10, lockless K6, same-stat K7).
  - `rust/crates/squeal-scheduler/src/queue.rs`, `rust/crates/squeal-engine/src/assembly/{mod,drive,plan,scan,complete,writer,run,groups,status}.rs`, `rust/crates/squeal-engine/src/keying/{observed,index}.rs`, `rust/crates/squeal-engine/src/assembly/host/{mod,report,python}.rs`.
- **Starting seam:**
  1. In `squeal-scheduler/src/queue.rs` (and `squeal-engine/src/assembly/{plan,drive,mod}.rs`), support explicit forced fresh dispatch (`Work.forced` / `engine.force_run(files)` or `request_forced(...)`) so kit runs can execute already-settled test files (including unchanged keys after Vitest K4/K5 misses) without touching real user scheduling semantics.
  2. In `squeal-engine/src/assembly/`, add a bounded kit inspection/observation surface (e.g. `KitObserver` / `KitTrace` attached only when requested by tests, zero runtime overhead when `None`) that records before release/ack:
     - `listed`: test paths on open/restart;
     - raw closure paths (`held`) and keyed closure paths (`keyed`) per test file, plus every project environment file including core additions (`listed` / `environmentFiles`);
     - on edit (`scan`/`recheck` for in-tree vs external edits): raw invalidate/recheck `recreated` with changed environment, `affected` direct/transitive distances, raw package imports (`packages`: `{ from, name }` for lockless JS K6 lookup!), project environment membership, and whether the edit changed file content hash even with identical size & mtime (`K7`!);
     - on run completion (`complete.rs` before `writer.rs` releases/acks): raw `end`, raw file outcomes (incomplete files, file errors, real check names & outcomes), and raw `observed` / `environmentObserved` paths from THIS run only;
     - keep raw runner facts strictly separate from conservative committed/published states!
  3. Verify `K6` lockless package lookup (from raw host closure/package imports) and `K7` same-stat (`utimes` restored, same byte size) invalidation/rekeying in `squeal-engine/src/keying/` and `assembly/`, and ensure `observedDirect.` marks are not conflated with arbitrary reverse-index hits.
- **Owned files:**
  - `rust/crates/squeal-scheduler/src/**`
  - `rust/crates/squeal-engine/src/**`
  - `rust/crates/squeal-engine/tests/assembly/**` and `rust/crates/squeal-engine/tests/assembly.rs` (NO new top-level `tests/*.rs` binaries!)
- **Do not touch:** `test/kit/**`, `test/contracts/**`, `.github/**`, `src/**`, `Cargo.lock`, `docs/board/**`, `rust/crates/squeal-daemon/**`.
- **Done when:**
  - `WorktreeEngine` exposes a clean, typed, documented kit observation & forced-dispatch API that directly supplies every field `test/kit/facts.ts` requires (except store-persisted `observedDirect.` which `032-308` reads via `Repo::read`, plus engine raw facts).
  - Unit/integration tests in `squeal-engine/tests/assembly/` prove: forced fresh dispatch on settled files, observer capturing raw closure/packages/affected/recreation/report/observed before release, lockless K6 package lookup, same-stat K7 content-hash change, and raw vs committed separation.
  - `~/.cargo/bin/cargo fmt --check`, `~/.cargo/bin/cargo clippy --locked -j 2 -p squeal-scheduler -p squeal-engine --all-targets -- -D warnings`, and `~/.cargo/bin/cargo test --locked -j 2 -p squeal-scheduler -p squeal-engine` pass cleanly (plus targeted ignored assembly tests on both Node 26.13.0 and 22.19.0).

### Row `032-309` (Part 2 — `032-309b`): `.github/workflows/rust-parity.yml` CI matrix for K1-K10 and Python/Jest
- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Update `.github/workflows/rust-parity.yml` to install `uv` + Python `3.10` and `3.13` (matching `.github/workflows/ci.yml` lines 322-327) BEFORE the ignored engine tests (so `032-305`'s Python K8 test and `032-308`'s pytest kit forms run cleanly), exclude `kit::` from the broad `store_and_engine` daemon invocation, and add a dedicated bounded step running the 69-form Rust kit (`cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine -- kit:: --ignored --test-threads=1`) on BOTH Node 22.19.0 and Node 26.13.0 with matching `PATH` and `SQUEAL_NODE`.
- **Read:** `.github/workflows/rust-parity.yml`, `.github/workflows/ci.yml` (lines 310-345, 445-470), `docs/specifications/032-rust-core/research/wave-10-kit-survey.md` (Section 4 item 7).
- **Owned files:** `.github/workflows/rust-parity.yml` ONLY.
- **Do not touch:** `rust/**`, `test/**`, `src/**`, `docs/board/**`.
- **Done when:**
  - `astral-sh/setup-uv@v10.3.0` (`version: "0.12.2"`, `enable-cache: true`) and `uv python install 3.10 3.13` run before the ignored `squeal-engine` step.
  - The broad `Clone daemon on both Node pairings` step adds `--skip kit::` so the kit does not double-run.
  - A dedicated step `Rust kit K1-K10 (69 forms on both Node versions)` runs `store_and_engine -- kit:: --ignored --test-threads=1` on both `$FLOOR_NODE` (22.19.0) and `$dev` (`.node-version`) with `PATH="${runtime%/*}:$PATH"` and `SQUEAL_NODE="$runtime"`, with an explicit `timeout-minutes: 25`.
  - YAML parses cleanly and matches repository workflow conventions (`GIT_NO_REPLACE_OBJECTS: "1"`, `CARGO_INCREMENTAL: "0"`, `failglob`).

## Sub-batch 10a-3 (1 Codex `gpt-6.3-astra` `high` worker)

### Row `032-308`: Consolidated Rust Kit K1-K10 journal runner (all 69 forms across all 4 packs)
- **Role:** Use `/worker`.
- **Shape:** slice.
- **Outcome:** Add one ignored serial module (`mod kit;`, test filter `kit::`) inside the existing consolidated `rust/crates/squeal-daemon/tests/store_and_engine.rs` binary that drives all **69 kit forms** (`12 Vitest + 13 node-test + 2x11 Jest 29/30 + 2x11 pytest 3.10/3.13`) end-to-end through real `Scratch::initialize`, `Writers`, shared scratch `store.sqlite`, and per-worktree `Journal` + `WorktreeEngine`, scoring every form through `test/kit/export-plans.ts --judge` and achieving **66 PASS + 3 KNOWN (Vitest 011 C12 only), 0 FAIL, 0 UNEXPECTED PASS** on BOTH Node 22.19.0 and Node 26.13.0.
- **Read:**
  - `test/kit/export-plans.ts`, `test/kit/facts.ts`, `test/kit/plan.ts`, `test/kit/assertions.ts`, `test/kit/judge.ts`.
  - `rust/crates/squeal-engine/src/assembly/kit.rs`, `rust/crates/squeal-engine/src/assembly/kit/report.rs`, `rust/crates/squeal-engine/tests/assembly/kit.rs`, `rust/crates/squeal-engine/tests/assembly/cancel.rs`.
  - `rust/crates/squeal-daemon/tests/store_and_engine.rs`, `rust/crates/squeal-daemon/tests/common/engine/journal.rs`, `rust/crates/squeal-daemon/src/journal/mod.rs`.
  - `docs/specifications/032-rust-core/research/wave-10-kit-survey.md` (Section 2).
- **Exact engine API from `032-307`:**
  - Call `e.enable_kit()` before stepping; hold dispatch (`hold_until(Some(u64::MAX))`) through discovery and edits (especially worktree `b` which must NEVER run!).
  - Inspect `e.kit().listed`, `closures[&TestFileRef].{held, keyed, imports}`, and `environment_files[project]` (including startup/core additions).
  - After writing fixture edits (`path`, removing `remove`, writing `beside`, restoring mtime for K7 `sameStat`), call `e.kit_edit(path, Change::{Add, Change})` (absolute external paths recheck only), wait until ready, and read `e.kit().edit.as_ref().unwrap().{affected(&file), recreated(&project), same_stat(), hash_changed()}`.
  - For runs: remove stale cut marker before a cut run, call `e.request_forced(&files, until)` when ready/idle, release hold, for K8 poll marker and call `e.cancel_with(CancelCause::Stop | CancelCause::StepDown)`, and immediately after EACH result ack drain `e.take_kit_run() -> Option<KitRun>` and re-hold until next dispatch.
  - For K10 `direct` marks: read persisted `observedDirect.` marks directly via `Repo::read` on the shared scratch `store.sqlite` (do NOT infer direct from keyed reverse edges!). On worktree `a` restart: retire `a`'s `Journal` cleanly and open a brand-new `Journal` reloaded from disk (never cloning the index).
- **Owned files:**
  - `rust/crates/squeal-daemon/tests/store_and_engine.rs`
  - `rust/crates/squeal-daemon/tests/kit/**` (submodules included by `store_and_engine.rs` — ZERO new top-level `tests/*.rs` binaries!)
  - `rust/crates/squeal-daemon/tests/common/engine/**` (generalize private init/linked helpers if needed without breaking existing tests)
  - Small real correctness fixes in `rust/crates/squeal-engine/src/**`, `rust/crates/squeal-hosts/src/**`, or `rust/crates/squeal-daemon/src/journal/**` ONLY if driving all 69 real forms uncovers a genuine Rust defect (keep each fix minimal, well-tested, and documented in your summary).
- **Do not touch:** `src/**`, `plugins/**`, `test/contracts/binary-gaps.ts`, `Cargo.lock`, `docs/board/**`, `.github/**`.
- **Done when:**
  - `kit::` test inside `squeal-daemon/tests/store_and_engine.rs` runs `--export`, `--prepare` (in caller-owned temp dir cleaned up even on failure), executes all **69 forms**, and passes `--judge` with **66 PASS, 3 KNOWN (Vitest 011 C12 only), 0 FAIL, 0 UNEXPECTED PASS** (asserting exact counts and form IDs!).
  - Verified on BOTH Node 26.13.0 and Node 22.19.0:
    `SQUEAL_NODE="$runtime" PATH="${runtime%/*}:$PATH" ~/.cargo/bin/cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine -- kit:: --ignored --test-threads=1`
  - Existing non-ignored `store_and_engine` tests (`cargo test --locked -j 2 -p squeal-daemon --features daemon-allocator --test store_and_engine`), `cargo fmt --check`, and `cargo clippy --locked -j 2 -p squeal-daemon --features daemon-allocator --all-targets -- -D warnings` all pass cleanly.
  - Files stay <= ~300 lines (split cleanly into `tests/kit/*.rs` submodules), `unsafe_code = "deny"`, zero live user store writes.

## R1 Repair (`reviews/wave-10a.md` FAIL on `cfa3951282`, 2 parallel Codex `gpt-6.3-astra` `high` workers)

Mechanism counts: B1 cancellation terminal-evidence preservation (repair #1 of 1 mechanism); B2 runner-kit import isolation (repair #1 of 1 mechanism); N1 EOF blank line trimmed here.

### Repair B1 (`032-305`): Preserve transmitted terminal report across racing cancel timeout / host loss
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10a.md` (B1), `rust/crates/squeal-engine/src/assembly/{run/flight.rs,run.rs,drive.rs,host/events.rs,host/routed/local.rs}`, `rust/crates/squeal-wire/src/client/tests/session.rs:240-290`, `rust/crates/squeal-engine/tests/assembly/cancel.rs`.
- **Owned files:** `rust/crates/squeal-engine/src/assembly/{run/flight.rs,run.rs,drive.rs,host/routed/local.rs}` and `rust/crates/squeal-engine/tests/assembly/cancel.rs`. Zero new top-level `tests/*.rs` binaries, zero wire format changes.
- **Fix:** Collect and retain any already-transmitted terminal `RunReport` independently of cancellation receipts, including on the host-loss path before host retirement (`drive.rs` / `flight.rs`), and fix the analogous receipt-first loop in `host/routed/local.rs:103-118`. Preserve raw evidence through ack, keep loss and stale-publication fences intact, never certify interruption without verified delivery, and bound the wait.
- **Done when:** Engine-boundary tests in `tests/assembly/cancel.rs` reproduce and pass: (1) stalled-host post-write terminal failure frame + racing `cancel_with(Stop)` preserves the terminal report rather than losing it (`End::Lost, raw=None`); (2) timely delivery; (3) negative receipt; (4) missing receipt with crash report; (5) genuine host loss without a report; (6) routed `local.rs` receipt-timeout / terminal preservation. `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-engine --all-targets -- -D warnings`, non-ignored `assembly` tests, and ignored `cancel::` + `kit::` tests pass on both Node 26.13.0 and Node 22.19.0.

### Repair B2 (`032-304`): Remove `plan.ts` import from `test/kit/node-test.test.ts` and add kit isolation guard
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10a.md` (B2), `test/kit/node-test.test.ts`, `test/kit/plan.test.ts`, `test/kit/driver.test.ts`, `test/kit/plan.ts`.
- **Owned files:** `test/kit/node-test.test.ts`, `test/kit/plan.test.ts`, `test/kit/driver.test.ts` ONLY.
- **Fix:** Move the preload and slow export assertions from `test/kit/node-test.test.ts` into `test/kit/plan.test.ts` (preserving every assertion), remove the `./plan.js` import from `test/kit/node-test.test.ts`, and add a test-side boundary guard in `test/kit/driver.test.ts` asserting no runner-specific kit file (`vitest.test.ts`, `node-test.test.ts`, `jest.test.ts`, `pytest.test.ts`) imports `plan.ts` (or another runner's pack).
- **Done when:** `pnpm run lint`, `pnpm run typecheck`, `pnpm exec vitest run test/kit/driver.test.ts test/kit/plan.test.ts test/runners/boundaries.test.ts` pass on both Node 26.13.0 and Node 22.19.0, AND `squeal impact src/runners/{pytest,jest,vitest}/adapter.ts --json` omits `test/kit/node-test.test.ts` while `squeal impact src/runners/node-test/adapter.ts --json` (or `squeal status`) still selects `test/kit/node-test.test.ts`.

## R2 Repair (`reviews/wave-10a-r2.md` FAIL on `dfda004c74`, human authorized `askSeq: 1672`, 1 Codex `gpt-6.3-astra` `high` worker)

Mechanism count: B1 routed local terminal-evidence capture (repair #2 of 1 mechanism, single-owner rule: `Local::wait` unconditionally stores the received terminal report into the run-scoped `LocalRun` slot regardless of `run.cancelled()`, and normal handoff clears it).

### Repair R2-B1 (`032-305`): Unconditional routed local terminal capture through pass `owned.close()` and late Stop
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10a-r2.md` (B1), `rust/crates/squeal-engine/src/assembly/host/routed.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`, `rust/crates/squeal-engine/src/assembly/run/flight.rs`, `rust/crates/squeal-engine/tests/assembly/cancel/terminal.rs`.
- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed.rs`
  - `rust/crates/squeal-engine/src/assembly/run/flight.rs` (only if needed to clear the fallback on normal handoff)
  - `rust/crates/squeal-engine/tests/assembly/cancel/terminal.rs` (or a submodule under `tests/assembly/cancel/` to keep files <= ~300 lines; ZERO new top-level `tests/*.rs` binaries)
- **Fix:** In `Local::wait`, record the received terminal report into the run-scoped `LocalRun` fallback slot **unconditionally** (independent of `run.cancelled()`), so it survives across `owned.close()` and filtering if Stop arrives late during Vitest teardown. Clear the fallback on normal handoff too so nothing leaks across dispatches. Do not extend cancellation grace, infer delivery from the worker flag, or publish a lost report.
- **Done when:**
  - Add the exact real Vitest `globalSetup` async teardown reproduction from `reviews/wave-10a-r2.md` (`group:suite:vitest`, `remote.alwaysLocal: ["**/a.test.mjs"]`, failing `a.test.mjs`, `globalSetup` teardown sleeping 3.5 s, Stop at marker +25 ms while teardown runs) into `tests/assembly/cancel/`: assert exact raw failure preserved through `pending_kit_report()` (including across rejected ack) and `take_kit_run()` after exact ack, `End::Lost` / `Decision::Stale`, `delivered == None`, and no current result.
  - Keep all existing R1 direct + routed receipt-first regression tests green.
  - Verify on BOTH Node 26.13.0 and Node 22.19.0: `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-engine --all-targets -- -D warnings`, non-ignored `assembly` tests, and ignored `cancel::` + `kit::` tests (`--test-threads=2`).

## R3 Single-Owner Class Repair (`reviews/wave-10a-r3.md` FAIL on `66266b6af3`, human authorized `askSeq: 1998`, 1 Codex `gpt-6.3-astra` `high` worker)

Human instruction (`askSeq: 1998`): "Make sure the class defect is addressed so we don't keep finding another case of the same issue every review round."

### Single-Owner Architecture Replacing Per-Leg Slot Patching (`032-305`)
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10a-r3.md`, `rust/crates/squeal-engine/src/assembly/host/routed.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/native.rs`, `rust/crates/squeal-engine/src/assembly/run/flight.rs`, `rust/crates/squeal-remote/src/lane/placement.rs`, `rust/crates/squeal-remote/src/lane/reports.rs`, `rust/crates/squeal-engine/tests/assembly/cancel/terminal.rs`.
- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/host/routed.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed/native.rs` (if native routed leg needs accumulator hook)
  - `rust/crates/squeal-engine/src/assembly/run/flight.rs`
  - `rust/crates/squeal-engine/tests/assembly/cancel/**` (and `tests/assembly/cancel.rs`; ZERO new top-level `tests/*.rs` binaries)
  - `rust/crates/squeal-remote/src/lane/mod.rs` (ONLY a one-line `pub use reports::merge_reports;` if `merge_reports` is not yet publicly reachable from `squeal-engine`)
- **Single-owner design closing EVERY case of the class:**
  1. Replace `LocalRun`'s single `Option<Value>` side-slot with ONE dispatch-scoped **`DispatchEvidence`** (`Arc<Mutex<DispatchEvidence>>`) owned by EVERY `Routed` host and shared with `Local` and `Native` (covering local JS, multi-leg local+local JS, remote-only passes, split local+remote passes, pass-owned `slow:`/`group:`/`beside:` Vitest, AND routed native pytest).
  2. `DispatchEvidence` holds cleanly separated fields (reset at `Routed::run` start, cleared completely on `handoff()` or `retire()`):
     - `complete: Option<Value>`: recorded IMMEDIATELY in `routed.rs` as soon as `owned.run(&files, &run)` or `r.run(&files, &run)` returns `Ok(report)`, **BEFORE `owned.close()` AND BEFORE `Inputs::filtered(...)`** (so ANY composite remote-only, local+remote, multi-local, or routed native answer already finished by the lane can NEVER be lost during `owned.close()` or filtering).
     - `received: Vec<Value>`: appends every completed local leg's terminal report in order in both `routed/local.rs` and `routed/native.rs` (starting a 2nd/Nth leg NEVER overwrites earlier legs). Check local-provenance validity before retaining in `routed/local.rs` so bogus remote provenance from local never leaks.
     - `current: Option<Pending<Value>>`: the currently active in-flight `Local::wait` receiver; `poll()` drains `current` into `received` as soon as `try_take()` returns `Ok(report)` (so even a cancel-receipt timeout or `deadline` expiry never drops that leg's reply).
     - `delivered: Option<bool>`: tracks verified cancel delivery of the active/final local leg (`handoff()` returns `delivered` and clears all state).
  3. On `retire()` (called by `Flight::lost` on timeout/loss):
     - Take & clear all state.
     - If `complete` is `Some(report)`, return `Some(report)` (the exact complete lane composite answer!).
     - Otherwise drain `current` (`try_take()?.ok()`) into `received`:
       - 0 legs -> `None`
       - 1 leg -> `Some(leg)` (exact single reply, untouched)
       - >=2 legs -> `Some(merge_reports(...))` in order using `squeal_remote::lane::merge_reports` (preserving every leg's `completedFiles`, `results`, `fileErrors`, `observed`, `end`, `failure`!).
     - Prefer a complete worker reply in `Flight::poll` when already available before calling `retire()`.
     - Never extend cancellation grace, never infer delivery from the worker flag, and never publish lost evidence (`Lost`/`Stale`, `bar_all`, `delivered == None`, neither file current).
  4. Audit `routed/native.rs` (routed pytest) and `routed.rs` (`r.run` and `owned.run`) to verify NO other leg or post-`run` close/filter step can drop an already-returned terminal report before handoff.
- **Done when:**
  - Add the exact R3 2-file split-local Vitest `globalSetup` teardown case (`a.test.mjs` fail via `alwaysLocal` + `b.test.mjs` pass via offline `whenLost: "local"` fallback, `cache: false`, Stop +25 ms after `b` marker with `closing` present) AND its no-Stop control to `tests/assembly/cancel/`: assert BOTH `a` fail AND `b` pass are preserved in raw through rejected and exact ack, `End::Lost` / `Decision::Stale`, `delivered == None`, and neither file current.
  - Add unit tests in `routed/local.rs` (or `routed.rs`) proving: (a) 2+ local legs accumulate in order without overwriting and merge via `merge_reports` on retire, (b) `complete` stored before `owned.close()` wins over partial legs on retire (covering remote-only & local+remote composite passes), (c) in-flight `current` drained alongside earlier `received` leg 1 on retire, and (d) normal handoff clears all fallback state cleanly.
  - Keep all existing R1 and R2 tests green (direct JS, 1-file Vitest teardown, receipt-first races, K8 live cuts, kit).
  - Verify on BOTH Node 26.13.0 and Node 22.19.0: `cargo fmt --check`, `cargo clippy --locked -j 2 -p squeal-remote -p squeal-engine --all-targets -- -D warnings`, non-ignored `squeal-engine` `--lib` and `--test assembly` tests, and ignored `cancel::` + `kit::` tests (`--test-threads=2`).

## R4 Single-Owner Routed Delivery Repair (`reviews/wave-10a-r4.md` FAIL on `a6bc971e04`, human authorized `askSeq: 2600`, 1 Codex `gpt-6.3-astra` `high` worker)

### R4-B1 (`032-305`): Single-owner routed cancellation delivery across all routed paths (no flag inference)
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10a-r4.md`, `rust/crates/squeal-remote/src/connect/run.rs`, `rust/crates/squeal-remote/src/lane/mod.rs`, `rust/crates/squeal-remote/src/lane/submit.rs`, `rust/crates/squeal-remote/src/lane/placement.rs`, `rust/crates/squeal-engine/src/assembly/host/routed.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/native.rs`, `rust/crates/squeal-engine/src/assembly/run/flight.rs`, `rust/crates/squeal-engine/tests/assembly/remote/routing.rs`, `rust/crates/squeal-engine/tests/assembly/remote/peer.cjs`, `rust/crates/squeal-engine/tests/assembly/cancel/terminal.rs`.
- **Owned files:**
  - `rust/crates/squeal-remote/src/connect/run.rs`
  - `rust/crates/squeal-remote/src/lane/mod.rs`
  - `rust/crates/squeal-remote/src/lane/submit.rs`
  - `rust/crates/squeal-remote/src/lane/placement.rs`
  - `rust/crates/squeal-remote/tests/remote/connect/transport.rs` (only if asserting `cancel` bool return)
  - `rust/crates/squeal-engine/src/assembly/host/routed.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed/native.rs`
  - `rust/crates/squeal-engine/src/assembly/run/flight.rs` (if needed; NEVER restore optimistic flag inference `delivery.is_none()` for routed hosts)
  - `rust/crates/squeal-engine/tests/assembly/cancel/**` (and `tests/assembly/cancel.rs`; ZERO new top-level `tests/*.rs` binaries)
  - `rust/crates/squeal-engine/tests/assembly/remote/routing.rs`
  - `rust/crates/squeal-engine/tests/assembly/remote/peer.cjs`
- **Single-owner design (one owner: `DispatchEvidence`):**
  1. **Keep `Flight::request` free of routed flag inference** (`delivered: delivery.is_none() && !self.routed`). Never equate transport success, a cancellation request, a missing file, or loss with delivery. Keep protocol 1 and the Stop controller contract unchanged.
  2. **Remote peer leg (`squeal-remote`):**
     - Change `RemoteHost::cancel` and `RemoteHost::cancel_id` (`connect/run.rs:49-63`) to return `Result<bool>` decoded strictly from the peer's actual boolean `Method::Cancel` reply (`reply.as_bool().ok_or(...)` or matching `squeal-wire` boolean receipt; treat non-bool strictly, never conflate `Ok(_)` with `true`).
     - Add an out-of-band delivery callback on `RunRequest` (e.g., `pub delivered: Option<Arc<dyn Fn(bool) + Send + Sync>>` with a helper method `record_delivered(&self, delivered: bool)`), wired by `Routed::run` into `DispatchEvidence::record_delivery(bool)` (only while active!).
     - In `Lane::wait_run` (`lane/submit.rs:27-36`), pass the peer's actual boolean reply from `host.call(|h| h.cancel_id(id, which, None))?` to `run.record_delivered(delivered)`. Notice `wait_run` can send both `Cancel::Signal` (`run.cancel`) and `Cancel::Stop` (`run.stop`): combine deliveries monotonically within a leg/dispatch (`prev.unwrap_or(false) || delivered`) so a later `Stop -> false` after an earlier `Signal -> true` never erases confirmed delivery, while a negative-only receipt stays `Some(false)` (distinct from `None` missing/late receipt).
     - Also check pre-launch / admission short-circuits (`lane/submit.rs:78-80,85-87` and `lane/placement.rs:59-61,77-79,90-92,120-122`): when the lane actively aborts an unlaunched leg specifically because `run.cancelled()` is true (not `self.ending()` alone unless cancelled, and never after all legs already completed), call `run.record_delivered(true)` so cancelling during admission wait or between local leg 1 and remote leg 2 produces `Cancelled`, NOT `Completed/Missing`.
  3. **Routed native pytest leg (`routed/native.rs:152-170`):**
     - When `run.cancelled()` is observed while the inner native job is running and `cancel.store(true, Ordering::Release)` is forwarded to the live inner job token (only once per leg, not on the outer flag before submission), record `evidence.record_delivery(true)` under the lock.
  4. **Local JS leg (`routed/local.rs`):**
     - Keep real `CancelDelivery` boolean (`true`/`false`) recorded through `DispatchEvidence::record_delivery(delivered)` (note: if an earlier local leg finished uncancelled with `None`/`Some(false)` and a later remote or local leg receives a verified `true`, `record_delivery` preserves `Some(true)`; if a leg receives `false` and no leg received `true`, `delivered` stays `Some(false)` so negative receipts remain distinct from `None` missing/late receipts and never mark `Cancelled`).
  5. **Loss & handoff invariants:** Keep `retire()` clearing cut/evidence on loss (`Lost`/`Stale`, `delivered == None`, `bar_all`, raw preserved independently of delivery), keep normal `handoff()` returning `Option<bool>` and clearing all fallback state.
- **Done when:**
  - `remote::routing::vitest_slow_pass_closes_even_on_cancel` passes on BOTH Node 26.13.0 and Node 22.19.0 through its PID/close assertions.
  - Add live routed pytest cancellation test (direct vs routed offline `whenLost: "local"` fallback, Python 3.13) asserting `End::Cancelled`, `Decision::Cancelled`, `delivered == Some(CancelCause::Stop)`, raw preserved through ack, and clean recovery on next run.
  - Add positive AND negative remote-only and split (local leg 1 + remote leg 2) cancellation cases in `tests/assembly/cancel/` (or `tests/assembly/remote/routing.rs`) checking raw through ack, delivered cause (`Some(Stop)` vs `None`), batch end (`Cancelled` vs `Completed`), file decisions (`Cancelled` vs `Missing`/`Accepted`), and recovery.
  - Verify on BOTH Node 26.13.0 and Node 22.19.0 (`~/.cargo/bin/cargo`, `-j 2`):
    - `cargo fmt --check`
    - `cargo clippy --locked -j 2 -p squeal-remote -p squeal-engine --all-targets -- -D warnings`
    - `cargo test --locked -j 2 -p squeal-remote --lib` and `--test remote`
    - `cargo test --locked -j 2 -p squeal-engine --lib` and `--test assembly`
    - `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2 cancel::`
    - `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2 kit::`
    - `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2 remote::routing::` (the FULL parent `remote::routing::` filter!)

## R5 Single-Owner Remote Stop Repair (`reviews/wave-10a-r5.md` FAIL on `f6bfc90a2b`, human authorized `askSeq: 3102`, 1 Codex `gpt-6.3-astra` `high` worker)

### R5-B1 (`032-305`): Separate per-run `Stop` from worker `shutdown` and submit both protocol 1 Stop controllers on remote peers
- **Role:** Use `/worker`. Shape: repair.
- **Read:** `docs/specifications/032-rust-core/reviews/wave-10a-r5.md`, `rust/crates/squeal-wire/src/runner/run.rs`, `rust/crates/squeal-remote/src/connect/run.rs`, `rust/crates/squeal-remote/src/connect/channel.rs`, `rust/crates/squeal-remote/src/lane/mod.rs`, `rust/crates/squeal-remote/src/lane/submit.rs`, `rust/crates/squeal-remote/src/lane/placement.rs`, `rust/crates/squeal-remote/src/lane/outcome.rs`, `rust/crates/squeal-remote/src/lane/settle.rs`, `rust/crates/squeal-remote/src/admission.rs`, `rust/crates/squeal-engine/src/assembly/host/routed.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`, `rust/crates/squeal-engine/src/assembly/host/routed/native.rs`, `rust/crates/squeal-engine/tests/assembly/remote/peer.cjs`, `rust/crates/squeal-engine/tests/assembly/remote/routing.rs`, `rust/crates/squeal-engine/tests/assembly/cancel/routed.rs`.
- **Owned files:**
  - `rust/crates/squeal-remote/src/connect/run.rs`
  - `rust/crates/squeal-remote/src/lane/mod.rs`
  - `rust/crates/squeal-remote/src/lane/submit.rs`
  - `rust/crates/squeal-remote/src/lane/placement.rs`
  - `rust/crates/squeal-remote/src/lane/outcome.rs`
  - `rust/crates/squeal-remote/src/lane/settle.rs`
  - `rust/crates/squeal-remote/src/admission.rs` (only if `AdmissionWait` needs `shutdown` in `exit`)
  - `rust/crates/squeal-remote/tests/remote/connect/transport.rs`
  - `rust/crates/squeal-remote/tests/remote/lane/concurrent.rs` (only if existing fake peer needs to answer both stop + signal frames)
  - `rust/crates/squeal-engine/src/assembly/host/routed.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed/local.rs`
  - `rust/crates/squeal-engine/src/assembly/host/routed/native.rs`
  - `rust/crates/squeal-engine/tests/assembly/remote/peer.cjs`
  - `rust/crates/squeal-engine/tests/assembly/remote/routing.rs`
  - `rust/crates/squeal-engine/tests/assembly/cancel/**` (ZERO new top-level `tests/*.rs` binaries)
- **Single-owner design (matching `squeal-wire/src/runner/run.rs` exactly):**
  1. **Separate per-run `Stop` from worker `shutdown` on `RunRequest` (`lane/mod.rs`, `routed.rs`):**
     - Add `pub shutdown: Arc<AtomicBool>` to `RunRequest` (default `Arc::default()`), plus helper `stopping(&self) -> bool` (`self.shutdown.load(Acquire)`).
     - In `routed.rs`: give `Flight` `run.stop.clone()` (NOT `run.cancel.clone()`!) for `Run::Native(reply, cancel)`, and wire `self.submit`'s worker-shutdown `stop` flag to `run.shutdown = stop;`.
     - Ensure `placement.rs`, `submit.rs`, `outcome.rs`, `settle.rs`, and `admission.rs` still stop promptly on `run.stopping()` (just like `self.ending()`), while `run.cancelled()` and `run.abort_before_launch()` check ONLY per-run cancellation (`run.cancel` / `run.stop`) so worker shutdown NEVER credits a per-run Stop delivery.
     - Check `routed/local.rs` and `routed/native.rs`: both check `run.cancelled()` (which is true for `run.stop`), and should also bail/cancel on `run.stopping()` during worker shutdown without crediting a per-run Stop delivery!
  2. **Submit BOTH protocol 1 controllers up front for per-run `Stop` (`connect/run.rs`, `lane/submit.rs`):**
     - Add `RemoteHost::cancel_stop_id(&self, id: i64) -> Result<bool>` (matching `squeal-wire/src/runner/run.rs:45-67`): submit BOTH `Method::Cancel` with `[id, "stop"]` AND `Method::Cancel` with `[id, "signal", "stop"]` up front via `self.channel.submit` (so waiting on stop first can NEVER strand a signal-only adapter), then decode both strict booleans and return `Ok(stop_found && signal_found)`.
     - In `Lane::wait_run` (`lane/submit.rs:27-36`):
       - When `run.stop.load(Acquire)` fires (per-run Stop), call `host.call(|h| h.cancel_stop_id(id))?` and pass that exact boolean (`stop_found && signal_found`) to `run.record_delivered(delivered)`. (Never credit a standalone `"signal"` without `"stop"` to `Stop`!)
       - When `run.cancel.load(Acquire)` fires without `run.stop` (standalone signal), send `Cancel::Signal` only (and do NOT credit it as a Stop receipt if `Stop` was requested; or only record for the requested cut).
       - When `run.stopping() || self.ending()` fires (worker shutdown, NOT per-run Stop), send cleanup cancellation (`cancel_stop_id` or `Cancel::Stop`) without crediting `run.record_delivered`.
     - Keep `DispatchEvidence` monotone accumulator, separate terminal capture, existing cancellation grace, and loss fence intact.
  3. **Strict fixture + real loopback proof:**
     - Make `tests/assembly/remote/peer.cjs` validate the run id, controller (`"stop"` vs `"signal"`), and reason (`"stop"` on signal when stopping) rather than ignoring arguments.
     - Add the real loopback held `node:test` test (actual 0.1.812 bundle, `loopback(&t, "node-test")`, both 700 ms and 3500 ms holds, `cancel_with(CancelCause::Stop)` after marker) asserting `End::Cancelled`, `Decision::Cancelled`, `delivered == Some(CancelCause::Stop)`, `done` marker absent at ack, raw preserved through ack, and clean recovery on the next run!
     - Keep `remote::routing::vitest_slow_pass_closes_even_on_cancel` (including distinct PID & close checks), routed native pytest, negative/positive remote-only & split cases, and R1/R2/R3 tests green.
- **Done when:**
  - Verify on BOTH Node 26.13.0 and Node 22.19.0 (`~/.cargo/bin/cargo`, `-j 2`):
    - `cargo fmt --check`
    - `cargo clippy --locked -j 2 -p squeal-remote -p squeal-engine --all-targets -- -D warnings`
    - `cargo test --locked -j 2 -p squeal-remote --lib` and `--test remote`
    - `cargo test --locked -j 2 -p squeal-engine --lib` and `--test assembly`
    - `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2 cancel::`
    - `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2 kit::`
    - `cargo test --locked -j 2 -p squeal-engine --test assembly -- --ignored --test-threads=2 remote::routing::` (FULL parent filter!)
