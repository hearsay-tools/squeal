# Pre-Wave 11 Briefs: `size-l` Perf Repair & Row `032-323` (`019 D5`)

Base commit: `origin/main` `ca17ee71af` (Run 6 paired `boat.dev` scorecards at landed Perf-v5 `96a60ba412` vs TS `ace84ed8f3`).
Standing models (human override): all workers, researchers, and reviewers run on **Codex `gpt-6.3-astra` @ `high`**.
Peer coordination: `@2462` owns Wave 10d-A (`writer/database.rs`, `journal/mod.rs`, `socket/owner.rs`, `service/{mod,registry,registry/history}.rs`, `bin/squeal_dev/hook/**`, `squeal-cli/src/remote/sleep.rs`) and Wave 10d-B (test/contract fixtures). Keep WS1/WS2/WS3 disjoint from `@2462`; hold `032-323` until Wave 10d-A lands `src/journal/mod.rs`.

## WS1: Instrument the real `size-l` paired fixture on `boat.dev` (research)

- **Role:** Use `/researcher`.
- **Shape:** research (experiment on one disposable `boat.dev` sandbox; delete sandbox and verify 404 before finishing).
- **Outcome:** Produce `docs/specifications/032-rust-core/research/size-l-profile-2026-12-18.md` with exact millisecond breakdowns from the real `size-l` paired fixture (2,000 test files / ~14,000 check states, `--profile oxlint`) on `boat.dev` so Workstreams 2 and 3 target measured hotspots instead of guesses.
- **Read first:** `bench/results/2026-12-18-ts-ace84ed8f3eb-vs-rust-96a60ba412a8-default-AMD-EPYC/scorecard.md`, `bench/boat-run.sh`, `bench/paired-cell.mjs`, `bench/paired-sessions.mjs`, `rust/crates/squeal-daemon/src/{registration/drive.rs,registration/evidence.rs,test_news/rows.rs,test_news/proof.rs,hook_read/**}`, `rust/crates/squeal-engine/src/assembly/{complete.rs,quiet.rs,run.rs,drive.rs,scan/cache.rs}`.
- **What to measure on the disposable `boat.dev` sandbox:**
  1. **Hooks (`preToolUse`, `postToolBatch`, `sessionStart`, `stop`):**
     - Silent `Edit` `preToolUse` (Run 6 pooled median 522 ms), spoken `Read` `postToolBatch` (435 ms), silent `Edit` `postToolBatch` (1,016 ms).
     - Separate millisecond spans for: admission/IPC, disk/environment comparison (`full_pass`, `git status`, stat walks), `test_news` read + guards (and row counts), durable inventory hashing, evidence construction (`registration/evidence.rs`), side projections (`code.sqlite`/`lint.sqlite`), edit reconciliation, and settlement/vote.
     - Explicitly record whether silent hooks succeeded or refused (and the refusal reason if any).
  2. **Multi-test `step 2` (9 tests) and `step 5` (25 tests) `status --wait` gaps** (Run 6: ~1.1-1.2 s initial gap + ~2.0-2.3 s second gap):
     - Separate checkpoint forced reconciliation (`refresh = true` while Tier 1 runs), clean-tier exclusion on paired flights (`can_verify_tier()`), rediscovery/re-keying (incl. scan cache discard), result ack, and retirement.
  3. **Long SQLite write holds** (`store.longWrites` 10-20 in Run 6: `main` `reconcile` 328-599 ms / ~55k changes, `main` `results` 340-636 ms / ~5.8k changes, `code` `reconcile` 259-628 ms):
     - Measure what inside those transactions takes the time (statements, row counts, news/guard work vs inventory upsert vs journal).
- **Method & safety:**
  - Add temporary/gated instrumentation in your own worktree ONLY to archive and push to one disposable `boat.dev` sandbox (`boat new --type default --no-env --ttl 7200 --name squeal-prof-ws1 --json`). Never run the benchmark on this local host.
  - Run the real `size-l` fixture (`--profile oxlint`, `--steps 24 --repeat 1` or matched Rust side via `bench/` scripts) on the sandbox, collect raw span data and compute p50/p95/max tables.
  - Delete the disposable sandbox (`boat delete <id> --yes`) and confirm `boat info <id>` fails (404 / not found), recording the command output in the findings file.
  - Revert ALL temporary Rust/bench instrumentation before finishing so your committed diff contains ONLY `docs/specifications/032-rust-core/research/size-l-profile-2026-12-18.md`.
- **Ownership:** Only `docs/specifications/032-rust-core/research/size-l-profile-2026-12-18.md` in final git state. No product code commits, no `Cargo.lock`, no `src/`, no `plugins/`, no `docs/board/**`, no live user store writes.
- **Done when:** `docs/specifications/032-rust-core/research/size-l-profile-2026-12-18.md` is committed with every finding tagged (`verified by experiment` / `read in source code`), exact ms span tables for hooks + `step 2`/`step 5` + long write holds, confirmed `boat info` 404 cleanup proof, and `pnpm run check:private` passes cleanly (no absolute home paths or private material).

## WS2: Proof-preserving paired-flight & waiting-checkpoint rediscovery repair (slice)

- **Role:** Use `/worker`.
- **Shape:** slice (pure TS parity, no spec change).
- **Outcome:** Eliminate the redundant `Dirty` rediscoveries on first waiting checkpoints and paired (`flight` + `sibling`) local JS flights, and allow acknowledged warm-lane `Kind::Batch` dispatch while the beside lane finishes independently, preserving full freshness and fallback proofs.
- **Read first:**
  - `docs/specifications/011-core/spec.md` (lines 129, 374), `docs/specifications/032-rust-core/spec.md` (D14, D15)
  - TypeScript parity references: `src/core/daemon/slow-instance.ts:37-42,84-90`, `src/core/scheduler/beside.ts`, `src/core/scheduler/step.ts:386-391`
  - Starting seams: `rust/crates/squeal-daemon/src/bin/squeal_dev/bench.rs:53-57`, `rust/crates/squeal-daemon/src/registration/drive.rs:224-248`, `rust/crates/squeal-engine/src/assembly/scan/cache.rs:37-53`, `rust/crates/squeal-engine/src/assembly/complete.rs:119-157`, `rust/crates/squeal-engine/src/assembly/drive.rs:109-118`, `rust/crates/squeal-engine/src/assembly/run.rs:90-104`, `rust/crates/squeal-engine/src/assembly/quiet.rs:106-120`
  - Existing contract test to preserve: `rust/crates/squeal-engine/tests/assembly/groups/batch.rs:70-104`
- **Required behavior:**
  1. **First waiting checkpoint joining active flight:** Allow a first waiting checkpoint (`Command::Checkpoint(q)` with `q.wait`) to join an active, adequately proven flight without forcing redundant `Dirty` rediscovery (which discards cached closure walks in `scan/cache.rs:37-53`), while strictly retaining withdrawal, peer, revision, and inventory checks. Fall back to full `Dirty` rediscovery whenever the flight/state is not adequately proven.
  2. **Clean-tier verification for paired local JS flights:** Extend `can_verify_tier()` / `verify_tier()` / `accept_results()` to paired (`flight` + `sibling`) local JS flights using separate, stable host proofs (checking adapter drift, observed inputs, environment, keys, disk stability, and supersession independently per flight).
  3. **Warm-lane continuation beside surviving beside flight:** Let acknowledged warm-lane work continue dispatching queued `Kind::Batch` work while the beside lane finishes its independent bookkeeping, retaining the second Vitest instance until the lane's batch and beside work drain (do NOT use beside process exit as the gate for resuming warm dispatch).
  4. **Fail-closed fallback:** Always fall back to full `Dirty` rediscovery on any ambiguous identity, adapter recreation, changed input, failed report, or withdrawn evidence.
- **Files owned:**
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/bench.rs`
  - `rust/crates/squeal-daemon/src/registration/drive.rs` (waiting-checkpoint refresh/confirm path only)
  - `rust/crates/squeal-engine/src/assembly/{complete,quiet,run,drive,flight,mod}.rs`, `rust/crates/squeal-engine/src/assembly/scan/cache.rs` (and closely related `assembly/` helpers as needed)
  - Tests in existing integration test modules under `rust/crates/squeal-engine/tests/assembly/` and `rust/crates/squeal-daemon/tests/store_and_engine/` (do NOT create new top-level `tests/*.rs` binaries)
- **Sibling-owned (DO NOT TOUCH):**
  - `@2462`: `squeal-daemon/src/writer/database.rs`, `squeal-daemon/src/journal/mod.rs`, `squeal-daemon/src/socket/owner.rs`, `squeal-daemon/src/service/{mod,registry,registry/history}.rs`, `squeal-daemon/src/bin/squeal_dev/hook/**`, `squeal-cli/**`
  - WS3: `squeal-daemon/src/test_news/**`, `squeal-daemon/src/hook_read/**`, `squeal-daemon/src/registration/evidence.rs`
  - Frozen/disallowed: `src/`, `plugins/`, `Cargo.lock`, `docs/board/**`. Keep `unsafe_code = "deny"` and zero live user store writes.
- **Done when:**
  - Preserves `rust/crates/squeal-engine/tests/assembly/groups/batch.rs:70-104` unchanged in contract.
  - Adds adversarial red-to-green regression tests covering: (a) waiting checkpoint joining an active proven flight without `Dirty` rediscovery and falling back when withdrawn/moved, (b) paired flights completing via clean-tier verification without double `Dirty` rediscovery, (c) concurrent edit / adapter drift / changed input / failed report / withdrawn evidence during paired flights falling back to full `Dirty` rediscovery with zero false passes, (d) warm-lane dispatching queued `Kind::Batch` while beside lane finishes independently (retaining second Vitest instance until drain).
  - `~/.cargo/bin/cargo fmt --check` and `~/.cargo/bin/cargo clippy --locked --all-targets -- -D warnings` pass (default and `--features daemon-allocator` if applicable).
  - Targeted `squeal-engine` and `squeal-daemon` tests pass, including `--ignored` live Vitest tests (`groups::batch` and new paired-flight/checkpoint tests) on BOTH Node 26.13.0 and Node 22.19.0 (`PATH=$HOME/.nvm/versions/node/v22.19.0/bin:$PATH`).
  - Benchmark cells to compare after integration: `size-l`, `ref`, `wt-3` (`--profile oxlint --steps 24 --repeat 3`).
