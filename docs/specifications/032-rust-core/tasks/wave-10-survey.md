# Wave 10 Survey: Kit K1-K10, Carried Host Evidence, and Paired boat.dev Benchmark

Spec: `docs/specifications/032-rust-core/spec.md` (D6, D8, D12 Wave 10, D14, D15), `docs/specifications/032-rust-core/status.md`, `docs/board/active/032-rust-core.md`.

Three parallel read-only `/researcher` tasks on Codex `gpt-6.3-astra` `high` to map exact seams, existing coverage, real defects, and smallest sound implementation plans for Slices 10a, 10b, and 10c. Zero product code edits, zero live user store writes, and zero `bench/` runs on this host.

## Topic 1: Kit K1-K10 and `SQUEAL_BIN` Black-Box Sweep (`research/wave-10-kit-survey.md`)

- **Role:** Use `/researcher`.
- **Outcome:** Produce `docs/specifications/032-rust-core/research/wave-10-kit-survey.md` with every finding tagged (`verified by experiment`, `read in source code`, `read in official docs`, `inferred`), mapping the exact plan for Slice 10a.
- **Read:**
  - `test/kit/driver.ts`, `test/kit/steps.ts`, `test/kit/worktrees.ts`, `test/kit/verdicts.ts`, `test/kit/scenarios/{index,types,k1..k10}.ts`, `test/kit/packs/{vitest,node-test,jest,pytest}.ts`, `test/kit/kit.test.ts` (or all `test/kit/*.test.ts`).
  - `test/contracts/binary-gaps.ts`, `test/contracts/cli/cli.parity.test.ts`, `test/helpers/squeal-bin.ts`, and all callers of `squealBin`/`squealArgv`.
  - `rust/crates/squeal-cli/src/main.rs`, `rust/crates/squeal-engine/src/assembly/`, `rust/crates/squeal-hosts/src/`, `rust/crates/squeal-daemon/src/service/`, `.github/workflows/rust-parity.yml`.
- **Questions to answer:**
  1. How does each of `K1` through `K10` (plus every pack variant across `vitest`, `node-test`, `jest`, `pytest`) work, including every `known` gap already documented for each pack?
  2. What is the cleanest, zero-TS-`src/`-edit way to run all 10 kit scenarios `K1`-`K10` (plus variants) across all 4 runner packs through the real Rust core (`squeal-engine` + `squeal-hosts` + `squeal-wire` + shared scratch `store.sqlite` / `squeal-daemon`), reusing existing consolidated integration test binaries (or one kit harness)? Compare driving via a Rust kit test suite vs driving via `test/kit/` with a Rust adapter/engine bridge. Name any gaps in `squeal-engine`, `squeal-hosts`, or `squeal-daemon` needed for all 4 packs (especially `jest`, `vitest`, `node-test`, `pytest`, K8 cancellation, K10 two worktrees + restart).
  3. Audit every `SQUEAL_BIN` black-box suite (`test/contracts/cli/`, `test/cli/`, `test/e2e/`, `test/daemon/`, `test/integration/`): which suites can already run against `rust/target/debug/squeal` right now, which commands/flags in `squeal-cli` pass vs fail, and which remain Wave 11 (`032-57` public launcher, `COMMAND_PATH_GAPS`) or Wave 12 (`D8` older store migration)?
  4. Run a targeted local verification (no full suite) of `SQUEAL_BIN=... pnpm exec vitest run test/contracts/cli/` (if `squeal` builds cleanly with `~/.cargo/bin/cargo build --locked -j 2 -p squeal-cli`) to confirm the current baseline.
- **Owned file:** `docs/specifications/032-rust-core/research/wave-10-kit-survey.md`. Commit it on your branch.

## Topic 2: Carried Wave 7 and Wave 9.5d Pre-Cutover Proofs (`research/wave-10-carried-evidence.md`)

- **Role:** Use `/researcher`.
- **Outcome:** Produce `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md` mapping every carried pre-cutover proof item, whether each needs a production fix or a host-evidence test (or both), and exact file ownership for Slice 10b.
- **Read:**
  - `docs/board/active/032-rust-core.md` (all carried notes from Waves 6, 7, and 9.5) and `docs/specifications/032-rust-core/status.md` (lines 93-156).
  - `docs/specifications/032-rust-core/reviews/wave-7.md`, `wave-7-r2.md`, `wave-7-r4.md`, and `research/wave-7-{producer,host-limit,slow-ci}.md`.
  - `rust/shims/pi/NOTES.md`, `rust/shims/pi/*.mjs`, `rust/crates/squeal-daemon/tests/hook_process/opencode/NOTES.md`, `rust/shims/opencode/*.mjs`.
  - `rust/crates/squeal-daemon/src/service/hooks/` (`drive/fast/`, `drive/slow/`, `drive/idle/`), `rust/crates/squeal-daemon/src/results/`, `rust/crates/squeal-daemon/src/context/`.
  - `rust/crates/squeal-engine/src/assembly/host/routed.rs` and `rust/crates/squeal-engine/tests/`.
- **Questions to answer:**
  1. **Wave 7 `S1`:** Trace the exact code path for an already-idle Claude consumer, real launch, then Ready with a failure at the saved key and no new prompt. Does the current Rust code pass or fail this scenario? What exact fix (if any) and what exact test in `hook_process` / `daemon_service` proves it without rebinding, replaying, or conflating launch contention with a busy private writer?
  2. **Wave 7 audit/host evidence (no D15 waiver):** Audit all four named items plus `032-253` producer metadata:
     - Oversized policies (>1 MiB encoded reply/seed limits),
     - Pi synchronous rejection (`rust/shims/pi/` when host send throws),
     - OpenCode wake races (`rust/shims/opencode/` and `hook_process/opencode/`),
     - 500 ms debug misses (check release-build timing and real OpenCode/host adapter timing),
     - `032-253` producer evidence (`research/wave-7-producer.md`: scratch producer writing `slow/state.ts` failure keys, `state/producers.ts` run/time, tier-start loads, and same-key flip notes). Check what is currently implemented vs missing in `squeal-daemon/src/results/` and `src/context/`.
  3. **Wave 7 `R2-S2`:** Trace `Fast Admit`'s separate prior comparison after bind vs first `Slow Poll` in both orders (`drive/fast/` and `drive/slow/`). Is there an actual race/lost-hold defect, or only missing serialization/proof? Name the exact single-owner fix and test seam.
  4. **Wave 9.5d carried note:** Inspect `squeal-engine/src/assembly/host/routed.rs` lines 166-216 (`beside:` pass / forced pass error handling through engine dispatch). Confirm exact behavior and where to pin it in `squeal-engine`'s existing consolidated test binary.
  5. Note which existing consolidated test binaries each Slice 10b proof belongs in (zero new top-level `tests/*.rs` binaries).
- **Owned file:** `docs/specifications/032-rust-core/research/wave-10-carried-evidence.md`. Commit it on your branch.

## Topic 3: Paired boat.dev Benchmark Architecture with Code and Lint Work (`research/wave-10-bench-design.md`)

- **Role:** Use `/researcher`.
- **Outcome:** Produce `docs/specifications/032-rust-core/research/wave-10-bench-design.md` specifying the exact design for Slice 10c: wiring `squeal-code-pass` and `squeal-lint` into `squeal-daemon`, building a matched paired Rust-vs-TS benchmark harness for `bench/boat-run.sh`, and selecting cells that fit cleanly in boat.dev runs without touching live user stores or shipping TypeScript `src/`/`plugins/`.
- **Read:**
  - `bench/README.md`, `bench/boat-run.sh`, `bench/run-all.mjs`, `bench/run-cell.mjs`, `bench/session.mjs`, `bench/lib.mjs`, `bench/summarize.mjs`, `bench/compare.mjs`, `bench/trend.mjs`, `bench/gen-project.mjs`.
  - `docs/specifications/032-rust-core/research/wave-6-smoke-r2.md` and `docs/specifications/025-performance/research/idle-ram-baseline.md`.
  - `rust/crates/squeal-daemon/Cargo.toml`, `rust/crates/squeal-daemon/src/bin/squeal-dev.rs`, `rust/crates/squeal-daemon/src/bin/squeal_dev/hook/`, `rust/crates/squeal-daemon/src/writer/`, `rust/crates/squeal-daemon/src/service/`, `rust/crates/squeal-code-pass/src/lib.rs`, `rust/crates/squeal-lint/src/lib.rs`, `rust/crates/squeal-cli/src/main.rs`.
- **Questions to answer:**
  1. **Code + lint daemon wiring:** What exact wiring is needed to connect `squeal-code-pass` and `squeal-lint` into `squeal-daemon` (over its existing scratch `code` and `lint` writers in `squeal-daemon/src/writer/`) so `squeal-dev` performs real code complexity/coverage and lint passes on worktree startup and edits, while keeping zero live user store writes and zero `squeal-cli` -> `squeal-daemon` coupling (D2)?
  2. **Matched paired `bench/` execution:** Trace every command and hook that `bench/run-cell.mjs` and `bench/session.mjs` invoke (`squeal start`, `squeal run --all --wait`, `squeal status --json`, `squeal status --wait 60000 <file> --json`, `squeal status`, `squeal impact --json`, `squeal stop`, plus `SessionStart`, `PreToolUse`, `PostToolBatch`, `Stop` hooks). What is the cleanest dev-only plugin/wrapper architecture so `bench/boat-run.sh` runs BOTH the tuned TypeScript plugin (`0.1.812` from `plugins/claude-code`) AND the Rust core (`squeal-dev` + `squeal` + bundled Node Vitest host) on the EXACT same boat.dev sandbox, same synthetic repo, same alternating cell order, with zero edits to `src/` or `plugins/claude-code`?
  3. **Accurate measurement & instrumentation:** Check `bench/lib.mjs` (`daemonPids()`, `storeProcessPids()`, `treeRss()`, `readDaemonLogs()`), PSS vs RSS measurement (`/proc/*/smaps_rollup`), cold/warm startup, first publication vs first result latency, SQLite lock/busy counts (`stats.writers.*.busyAttempts` / `busyUs`), transient children, and idle writes. Identify every place `bench/` assumes Node `squeal.mjs daemon <root>` or TS log lines and how to generalize `bench/` cleanly so both TS and Rust are measured identically and fairly (including code + lint work!).
  4. **Cell matrix & time budget:** Recommend the exact paired cell matrix (e.g., `ref`, `wt-3`, `wt-6`, plus a code+lint enabled cell or config, and `size-l` or `store-7g-wt3`) and `--repeat` count that fits comfortably inside boat.dev's TTL and gives rock-solid paired evidence for `bench/results/` and `bench/results/TREND.md`.
  5. **DO NOT run `bench/` locally or spawn any boat.dev sandbox** during this survey.
- **Owned file:** `docs/specifications/032-rust-core/research/wave-10-bench-design.md`. Commit it on your branch.
