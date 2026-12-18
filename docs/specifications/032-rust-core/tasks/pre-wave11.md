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

## WS3: Eliminate repeated 14k-row SQL news/guard scans, context scans, and edited-post refusals/reconcile churn (slice)

- **Role:** Use `/worker`.
- **Shape:** slice (proof-preserving performance repair guided by WS1 report `docs/specifications/032-rust-core/research/size-l-profile-2026-12-18.md`).
- **Outcome:** Replace repeated 14k-row whole-state SQL news/guard/context scans with exact incremental/writer-fenced proofs, fix the 19/19 `Edit post` spurious `Unavailable` (`Miss`) refusal when the edit's own flight starts between `Fresh` and `Confirm`, and eliminate redundant edited-post inventory/witness churn while preserving `2/2/3` disk freshness and all `001`/`005`/`011`/`019`/`032 D3/D5/D15` contracts.
- **Read first:**
  - `docs/specifications/032-rust-core/research/size-l-profile-2026-12-18.md` (exact WS1 spans!)
  - `rust/crates/squeal-daemon/src/test_news/{NOTES.md,mod.rs,rows.rs,proof.rs,budget.rs}`
  - `rust/crates/squeal-daemon/src/hook_read/{NOTES.md,guard.rs,owner/projection.rs,owner/durable.rs}`
  - `rust/crates/squeal-daemon/src/context/{NOTES.md,external.rs}`
  - `rust/crates/squeal-daemon/src/registration/evidence.rs`
  - `rust/crates/squeal-daemon/src/inventory/mod.rs`, `rust/crates/squeal-daemon/src/results/inventory.rs`, `rust/crates/squeal-daemon/src/results/history.rs`
  - `rust/crates/squeal-daemon/src/service/hooks/drive/boundary/ordinary.rs`
  - `rust/crates/squeal-daemon/src/writer/{mod.rs,transaction.rs}`
- **Required changes (measured targets from WS1):**
  1. **Incremental/cached `test_news::read` + `Guard::revalidate` + `Context status`:**
     - WS1 showed `test_news::read` (`105-132 ms`) + `Guard::revalidate` (`83-85 ms` each, 2x on pre-Edit, 5x on Stop) + `Context status` (`31 ms` pre/post, `255 ms` Stop) account for **72% of `preToolUse` (`269/376 ms`)** and **63% of `Read post` (`192/304 ms`)** by rescanning all 14k `known_states` + 2k witness files + SHA-256 digests on every call.
     - Replace repeated whole-inventory SQL walks with equivalent incremental/delta or writer-fenced cached proofs keyed/fenced by SQLite `PRAGMA data_version` AND `Main` writer commit epoch (invalidating/falling back to full scan immediately on any external write, rollback, or unexpected mutation). Maintain exact bit-for-bit parity with the full scan (same digest/decision/budget errors across consumer views, peer healing, rekeying, withdrawals, delisting, oversize limits, and multi-worktree contention).
  2. **Fix 19/19 `Edit post` spurious `Unavailable` (`Miss`) refusal:**
     - WS1 proved `Edit post` failed 19/19 because `Fresh` captured an idle snapshot (`ledger = None`), then the engine dispatched the edit flight (`running = true`), then `Confirm` bound a running `ledger` (`Some(...)`) + running phase/tier, and `hook_read/owner/projection.rs:confirm` rejected equality as `engine changed`.
     - Fix proof-preservingly so starting a flight against the exact same proven revision/inventory/witnesses does not spuriously refuse an `Edit post` hook, while STILL failing closed on any actual revision change, withdrawal, inventory/key change, result commit, policy change, or disk movement.
  3. **Eliminate redundant edited-post reconciliation & inventory churn (strictly preserving frozen SQLite store semantics):**
     - Check `inventory/mod.rs` and `results/inventory.rs` (`Main reconcile` did 55,527 changes / 106 ms on fast CPU and 328-599 ms on Run 6 CPU, including 27 ms verifying 2k file witnesses & digests and 30 ms restoring `known_states`). Eliminate redundant unchanged-file witness re-hashing and redundant rewrites ONLY where frozen `032 D3`/`D5` SQLite schema & reader contracts (`test/contracts/store/`, `squeal-status`, `squeal-states`, `squeal-daemon`) remain 100% invariant. Keep tests-first withdrawal ordering intact.
  4. **Preserve hook freshness:** Do NOT weaken `2/2/3` disk confirmation or replace it with watcher-only liveness. Preserve exact vote/settlement fencing and all `001`/`005`/`011`/`019`/`032 D15` contracts.
- **Files owned:**
  - `rust/crates/squeal-daemon/src/test_news/**`
  - `rust/crates/squeal-daemon/src/hook_read/**`
  - `rust/crates/squeal-daemon/src/context/**`
  - `rust/crates/squeal-daemon/src/registration/evidence.rs`
  - `rust/crates/squeal-daemon/src/inventory/**`
  - `rust/crates/squeal-daemon/src/results/{inventory,history}.rs`
  - `rust/crates/squeal-daemon/src/writer/{mod,queue,transaction}.rs` (epoch/invalidation hook only; NEVER `writer/database.rs`)
  - `rust/crates/squeal-daemon/src/service/hooks/drive/boundary/ordinary.rs` (only if needed)
  - Tests in existing `rust/crates/squeal-daemon/tests/` modules (`tests/hook_read/`, `tests/registration/evidence.rs`, `tests/results/`, `tests/inventory/`, `tests/context_confirm/`; NO new top-level `tests/*.rs` binaries)
- **Sibling-owned (DO NOT TOUCH):**
  - `@2462`: `writer/database.rs`, `journal/mod.rs`, `socket/owner.rs`, `service/{mod,registry,registry/history}.rs`, `bin/squeal_dev/hook/**`, `squeal-cli/**`, `tests/registration/remote*`, `tests/hook_process/{fixture.rs,history/start.rs}`, `tests/socket_owner/main.rs`
  - WS2: `squeal-engine/**`, `squeal-scheduler/**`, `squeal-daemon/src/registration/drive.rs`, `squeal-daemon/tests/registration/warm.rs`, `squeal-daemon/src/bin/squeal_dev/bench.rs`
  - Frozen/disallowed: `src/`, `plugins/`, `Cargo.lock`, `docs/board/**`, live user stores. Keep `unsafe_code = "deny"`.
- **Done when:**
  - Differential/adversarial tests prove exact parity between the incremental/cached `test_news` + `Guard::revalidate` + `Context status` path and a fresh uncached full SQLite scan across consumer views, peer healing, rekeying, withdrawals, delisting, external SQLite mutation (`PRAGMA data_version` change), rollback, oversize budget refusals, and multi-worktree contention.
  - Regression tests prove `Edit post` succeeds (not spurious `Unavailable`/`Miss`) when the edit's flight starts on the same proven inventory, and still fails closed when revision/withdrawal/key/result/disk changes.
  - Local verification only (do NOT create `boat.dev` sandboxes): `cd rust && ~/.cargo/bin/cargo fmt --check`, `~/.cargo/bin/cargo clippy --locked --all-targets -- -D warnings` (default + `--features daemon-allocator`), and targeted `squeal-daemon` tests pass cleanly (including on Node 22.19.0 + Node 26.13.0 for any Node-touching tests).
  - Benchmark cells to compare after integration: `size-l`, `ref`, `wt-3` (`--profile oxlint --steps 24 --repeat 3`).

## WS2 Repair R1: Close `reviews/pre-wave11-ws2.md` B1, B2, B3, and S1 (repair)

- **Role:** Use `/worker`.
- **Shape:** repair (first repair round for WS2 on `588ebc3675`, closing B1, B2, B3, and S1 from `docs/specifications/032-rust-core/reviews/pre-wave11-ws2.md`).
- **Outcome:** Close all three proven blockers (B1, B2, B3) and should-fix S1 in `squeal-engine/src/assembly/**` without touching scheduler/daemon/WS3 files, preserving `groups/batch.rs:70-104` and warm continuation before beside exit.
- **Read first:** `docs/specifications/032-rust-core/reviews/pre-wave11-ws2.md`, `rust/crates/squeal-engine/src/assembly/{run/poll.rs,run.rs,run/launch.rs,complete.rs,drive.rs,quiet.rs}`, `rust/crates/squeal-engine/src/outcomes/report.rs`, `rust/crates/squeal-engine/tests/assembly/groups/batch/paired.rs`.
- **Fixes required (all 4):**
  1. **B1 (partial cancellation producer proof):** Require the producing session's own stable proof for every completed file that might be accepted, even when `!f.clean()` (such as partial cancellation). Preserve verified whole files on cancellation; if the producing session cannot attest them (missing or differing environment/proof), withhold those files rather than letting a replacement host vouch for them. Keep unfinished files' cancellation/timeout decisions and empty-crash semantics. Add the exact real-Vitest differing-env partial-cancellation reproduction (no wrapper, `tierSize: 2`, `b+c` edits) AND a matching-env control for both slot orders.
  2. **B2 (invalid result identity must trigger Dirty rediscovery):** Share `outcomes/report.rs` selection/evidence validation with clean eligibility, or explicitly withdraw the clean proof / force `Dirty` rediscovery on invalid projection before admitting a checkpoint or next dispatch. Add regression tests for foreign `results[0].check.testPath` and foreign file-error rows with exact `completedFiles`, asserting both non-accepted decision AND a new discovery fence (epoch advances / rediscovery runs).
  3. **B3 (beside host proof error must not kill independent warm batch):** Handle a failed owned-pass proof (`recheck` or `environment` RPC error in `poll.rs`) locally on that flight: bar its evidence, retire its host, and request rediscovery while keeping the sibling producer alive through its own terminal report and exact ack. Add tests for malformed reply and failed recheck while the other gate is held, including during writer retry.
  4. **S1 (immediate launch error after registration):** In `run/launch.rs` + `quiet.rs`, handle a synchronous `run` send error after `outcomes.start` / slot installation locally for that failed launch without losing the active sibling, verifying one `NotStarted`, no sibling loss, and proper capacity charge release.
- **Files owned:**
  - `rust/crates/squeal-engine/src/assembly/**`
  - `rust/crates/squeal-engine/tests/assembly/groups/batch/paired.rs` (and `rust/crates/squeal-engine/tests/assembly/` helpers only as needed; preserve `groups/batch.rs:70-104` byte-identically!)
- **DO NOT TOUCH:** `squeal-daemon/**`, `squeal-scheduler/**`, `squeal-cli/**`, `src/`, `plugins/`, `Cargo.lock`, `docs/board/**`, live user stores. Do NOT spin up `boat.dev` sandboxes.
- **Done when:** All 4 reproductions (B1 differing + matching both orders, B2 foreign result + file-error with epoch advance, B3 malformed + failed recheck incl. writer retry, S1 launch send failure) pass on BOTH Node 26.13.0 and Node 22.19.0 (`cargo test --locked -p squeal-engine --test assembly -- --ignored --test-threads=2 groups::batch cancel::vitest`), `cargo fmt --check`, and `cargo clippy --locked -p squeal-engine --all-targets -- -D warnings` pass cleanly.

## WS3 Repair R1: Close `reviews/pre-wave11-ws3.md` B1 and B2 (repair)

- **Role:** Use `/worker`.
- **Shape:** repair (first repair round for WS3 on `4aa7a5d6f3`, closing B1 and B2 from `docs/specifications/032-rust-core/reviews/pre-wave11-ws3.md`).
- **Outcome:** Restrict `writer::epoch` cache eligibility to explicit pre-mutation read/guard stages (closing the open `DML RETURNING` cursor gap) and restrict same-ledger Edit launch normalization to phase-independent drafts (closing stale hold-end queued-vs-running counts).
- **Read first:** `docs/specifications/032-rust-core/reviews/pre-wave11-ws3.md`, `rust/crates/squeal-daemon/src/writer/{mod.rs,transaction.rs}`, `rust/crates/squeal-daemon/src/test_news/{mod.rs,cache.rs,parity.rs}`, `rust/crates/squeal-daemon/src/registration/evidence.rs`, `rust/crates/squeal-daemon/src/hook_read/**`, `rust/crates/squeal-daemon/src/context/delivery.rs`.
- **Fixes required:**
  1. **B1 (`writer::epoch` open `DML RETURNING` gap):** Do not rely on `total_changes` to claim an arbitrary write-callback transaction has not mutated yet. Restrict `writer::epoch` cache reuse to explicit pre-mutation stages (`writer::snapshot` read-only transactions and explicit pre-mutation `Guard::revalidate` / `Guard` checks before arbitrary callback SQL runs, or invalidate cache eligibility for any ordinary write-callback `tx` once user SQL runs). Add an adversarial regression test executing `INSERT INTO consumer_views ... RETURNING check_id` with one `rows.next()` and an open cursor, proving `Guard::revalidate` and `test_news::read` match an independent full uncached scan on the same transaction.
  2. **B2 (stale hold-end queued-vs-running counts under same-ledger Edit launch normalization):** Restrict same-ledger idle->running `Edit post` launch normalization to phase-independent drafts (where no hold-end or queued-vs-running count text depends on queued vs running), or reproject cleanly before offering when phase-dependent text is present (never at vote). Add a live regression test seeding `Facts.holds = [{"id":"merge","ended":{"cause":"merge"}}]` during same-ledger Edit dispatch on both Node 26.13.0 and Node 22.19.0, proving stale `"1 test file queued"` is NOT emitted while the flight is `Running`, while ordinary silent/phase-independent `Edit post` still succeeds without spurious `Unavailable`/`Miss`.
- **Files owned:** Same WS3 files (`writer/{mod,transaction}.rs`, `test_news/**`, `hook_read/**`, `context/**`, `registration/evidence.rs`, existing `squeal-daemon/tests/` modules). Do NOT touch `@2462` or WS2 files, `src/`, `plugins/`, `Cargo.lock`, `docs/board/**`, or live stores; do NOT create `boat.dev` sandboxes.
- **Done when:** Both B1 and B2 regression tests pass locally on Node 26.13.0 and Node 22.19.0, `cd rust && ~/.cargo/bin/cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` (default + `--features daemon-allocator`), and targeted `squeal-daemon` tests pass cleanly.

## WS4 (`032-323`) Repair R1: Close `reviews/pre-wave11-032-323.md` B1–B6 and S1 (repair)

- **Role:** Use `/worker`.
- **Shape:** repair (first repair round for row `032-323` on `f2737251c7`, closing B1–B6 and plausible S1 from `docs/specifications/032-rust-core/reviews/pre-wave11-032-323.md`).
- **Outcome:** Close all six proven blockers (B1 concurrent `HEAD` observation loss, B2 unstaged lockfile deletion environment difference, B3 restored no-op deferred FIFO journal cursor, B4 nonexclusive moved-HEAD sync independent of ordinary `Refresh`, B5 first-pass in-flight lint commit release, B6 CRLF/converted lint release) and plausible S1 (`check-ignore` symlink semantics).
- **Read first:** `docs/specifications/032-rust-core/reviews/pre-wave11-032-323.md`, `rust/crates/squeal-daemon/src/registration/analysis/commit/{mod,tree,store,tests,lint}.rs`, `rust/crates/squeal-daemon/src/journal/batch.rs`, `rust/crates/squeal-daemon/src/registration/{drive.rs,drive/refresh.rs,handle.rs,analysis/mod.rs,analysis/lint.rs}`, `rust/crates/squeal-engine/src/{install/mod.rs,assembly/groups.rs}`, `rust/crates/squeal-lint/src/pass/moment.rs`.
- **Fixes required:**
  1. **B1:** Separate ordered `HEAD` observations from disposable key snapshots in `commit/mod.rs` + `registration/analysis/mod.rs`; retry superseded initial reports with valid evidence (never queue old keys) and discard obsolete `updated: true` updates. Add gated `ls-tree` A -> commit B test asserting `[B, A]`, `B.from = A`, no older `waiting`, and no late `updated: true` for A replacing B.
  2. **B2:** Compare effective lock and patch selections on both sides (`squeal-engine/src/install/mod.rs`, `assembly/groups.rs`, `commit/{tree,tests}.rs`), including removal and fallback without marking every unused candidate active. Add tracked `bun.lock` unstaged-deletion test asserting `notDetermined: 1`, `through: ["bun.lock"]`, no commit ask, no borrowed failure, frozen key format intact.
  3. **B3:** In `journal/batch.rs`, compare against durable prior `HEAD` so unchanged restarts keep the deferred FIFO cursor check instead of rewriting `head-move` under an immediate writer lock. Verify `journal::recovery::noop_checks_the_cursor_at_its_fifo_position_and_never_acks_a_stale_pass` passes unchanged plus unborn and empty moves.
  4. **B4:** Keep ordinary `Refresh` / non-wait `Checkpoint(refresh)` at their normal inventory fence (never wait on `analysis.preparing()` or hold the refresh slot for Git); give only moved-HEAD tool sync a separate, nonexclusive bounded 500 ms wait. Test stalled Git with concurrent `refresh` and `fresh` proof.
  5. **B5:** Distinguish an in-flight first lint listing from a disabled/unavailable provider in `commit/lint.rs` + `commit/mod.rs` + `registration/analysis/lint.rs`; preserve release intent across first keying, revalidate blob/policy, release once on the normal lint lane, and update once; keep disabled/unavailable providers out of indefinite waits.
  6. **B6:** Carry proven raw-to-stored blob match (CRLF / git conversion) through lint commit release, wait, and judgment (`commit/lint.rs`, `squeal-lint/src/pass/moment.rs`) without changing persistent lint keys, rechecking on edits. Cover CRLF clean, LF clean, and genuinely unstaged change.
  7. **S1:** Use conservative `check-ignore` semantics for symlinked/absent-from-commit paths in `commit/tree.rs` (matching TS `src/core/watcher/git.ts:20-47`) with a linked-project vs ignored-link test.
- **Files owned:** Same `032-323` Rust files (`squeal-daemon/src/{journal/batch.rs,registration/**,service/hooks/drive/boundary/ordinary.rs}`, `squeal-engine/src/{install/mod.rs,assembly/groups.rs}`, `squeal-lint/src/pass/moment.rs`, existing integration test modules under `squeal-daemon/tests/` and `squeal-engine/tests/`). No new top-level `tests/*.rs` binaries; no `src/`, `plugins/`, `Cargo.lock`, `squeal-cli/**`, `docs/board/**`, live stores, or `boat.dev` sandboxes; keep `unsafe_code = "deny"`.
- **Done when:** All B1–B6 and S1 regressions PLUS `journal::recovery::noop_checks_the_cursor_at_its_fifo_position_and_never_acks_a_stale_pass` pass locally on BOTH Node 26.13.0 and Node 22.19.0, `cargo fmt --check`, both Clippy profiles (`default` + `--features daemon-allocator`), `cargo tree -p squeal-cli`, and `pnpm run check:private` pass cleanly.

## WS4 (`032-323`) Repair R2: Close `reviews/pre-wave11-032-323-r2.md` B5 (repair, human-authorized `askSeq: 2722`)

- **Role:** Use `/worker`.
- **Shape:** repair (narrow single-owner repair for `reviews/pre-wave11-032-323-r2.md` B5 only on `5c2c147260`, authorized by human `askSeq: 2722`).
- **Outcome:** Close both proven B5 reproductions (B5a: second commit while first lint listing is gated loses A's valid unacknowledged lint release; B5b: stale `lint-off:<scope>` from a prior generation vetoes an active first listing after re-enabling lint) with a single owner for pending commit lint release intents, while preserving B1–B4, B6, and S1 intact.
- **Read first:** `docs/specifications/032-rust-core/reviews/pre-wave11-032-323-r2.md`, `rust/crates/squeal-daemon/src/registration/analysis/{mod.rs,lint.rs,commit/mod.rs,commit/lint.rs}`, `rust/crates/squeal-daemon/tests/registration/commit/lint.rs`.
- **Design & fixes required:**
  1. **Single owner for pending commit lint release intents (B5a):** Keep outstanding commit lint release intents keyed by `(tool, path, proven raw blob)` independently of report retention (and never wipe them on a newer `HEAD` or replace the whole tool map when a new release arrives).
     - Across a newer `HEAD` (e.g. `A -> empty B`, `A -> B adding other.js`), carry/merge still-valid unacknowledged intents after revalidating against current `policy` (`enabled && group_of(tool).at == LintMoment::Commit`), current `input.files` (`blob == raw`), and current commit evidence (prune any path whose current commit/disk differs or was edited/deleted in `B`, never releasing edited bytes).
     - In `registration/analysis/lint.rs::run_tool`, consume ONLY the exact `(path, raw_blob)` entries that were just acknowledged (or proven off/failed for that pass), never `remove(&tool)` wiping newer concurrent requests for the same tool.
     - Keep report retention unchanged: do NOT revive older `A.waiting` or emit a late `updated: true` for A; `A`'s valid lint work executes once and updates the eligible newest report once (when B is eligible) or runs to completion without leaving `case.js` stuck `pending`.
  2. **Provisional first listing despite stale `lint-off` (B5b):** When the current lint generation is actively listing (`status.pending && status.revision.is_none() && !status.problem`), treat the tool as provisionally active even if an older `lint-off:<scope>` marker exists in SQLite from a previous generation.
     - Do not report stale `off: <reason>` while the new generation's first listing is in flight (report `"the lint pass has not listed the changed files yet"` and record waiting/release intent).
     - In `registration/analysis/lint.rs::run_tool`, when `!cursor_exists || lint_off_exists`, run the normal lint pass first so the current generation establishes availability (clearing `lint-off` and establishing the new cursor, OR proving `report.off.is_some() || report.failed.is_some()` and dropping the intent without persisting a release), and only persist `trigger::release` after current availability is established.
     - Keep the generation-conditional writer, zero new persistent keys, and ensure truly disabled/unavailable providers end waiting immediately once the current lane proves `off`/`failed`.
  3. **Exact red-to-green tests (`tests/registration/commit/lint.rs`):** Extend the gated `ls-files` lint commit tests to cover:
     - B5a variant 1: `A` (enable lint + `case.js` `debugger;`) -> gated -> empty commit `B` -> ungate (`case.js: fail`, released/committed, `wakeAt: null`, `[B, A]` order preserved, no older `waiting` / no late A update).
     - B5a variant 2: `A` -> gated -> commit `B` adding `other.js` (`debugger;`) -> ungate (both `case.js: fail` and `other.js: fail`, both released/committed, `wakeAt: null`, one transition per valid blob, eligible newest report updated once).
     - B5b: start enabled without Oxlint (wait `lint-off`), disable + commit + refresh, install Oxlint, gate `ls-files` + re-enable lint + commit `case.js` -> verify initial report does not report stale `off`, ungate -> cursor succeeds, `lint-off` cleared, `case.js: fail`, updated report has finding, `wakeAt: null`.
     - Retain disabled, still-unavailable, single-HEAD, CRLF, and edited-while-gated negative controls (edited bytes never released).
- **Files owned (narrow!):**
  - `rust/crates/squeal-daemon/src/registration/analysis/{mod.rs,lint.rs}`
  - `rust/crates/squeal-daemon/src/registration/analysis/commit/{mod.rs,lint.rs}`
  - `rust/crates/squeal-daemon/tests/registration/commit/lint.rs` (and `tests/registration/commit/` helpers only if strictly needed)
- **DO NOT TOUCH:** Any other `032-323` closed areas (B1–B4, B6, S1), `squeal-engine/**`, `squeal-lint/**`, `squeal-scheduler/**`, `squeal-cli/**`, `src/`, `plugins/`, `Cargo.lock`, `docs/board/**`, live user stores, or `boat.dev` sandboxes. Keep `unsafe_code = "deny"`.
- **Done when:** All new B5a (both variants) + B5b tests plus existing `commit::`, `journal::recovery::`, `faults::publication::commit_sync_does`, and `hook_process` `commit::` tests pass locally on BOTH Node 26.13.0 and Node 22.19.0, `cargo fmt --check`, both Clippy profiles (`default` + `--features daemon-allocator`), `cargo tree -p squeal-cli`, and `pnpm run check:private` pass cleanly.

## WS4 (`032-323`) Repair R3: Close `reviews/pre-wave11-032-323-r3.md` cached-revisit B5a (repair, human-authorized `askSeq: 3273`)

- **Role:** Use `/worker`.
- **Shape:** repair (surgical repair for the sole remaining R3 blocker in `docs/specifications/032-rust-core/reviews/pre-wave11-032-323-r3.md`, authorized by human `askSeq: 3273`).
- **Outcome:** Decouple `Releases` proof renewal from creating a new commit report so revisiting a `HEAD` whose report is already cached in `self.reports.reports` still verifies outstanding unacknowledged lint release intents asynchronously against the current snapshot and target tree, reuses the saved report unchanged, and wakes the lint lane only for surviving valid intents.
- **Read first:** `docs/specifications/032-rust-core/reviews/pre-wave11-032-323-r3.md`, `rust/crates/squeal-daemon/src/registration/analysis/commit/{mod.rs,tree.rs,lint.rs}`, `rust/crates/squeal-daemon/tests/registration/commit/lint.rs`.
- **Fix required:**
  1. In `registration/analysis/commit/mod.rs`:
     - Add `is_empty(&self) -> bool` on `Releases` (checking `self.pending.is_empty()`).
     - When `self.reports.observations.front()` hits a cached report in `self.reports.reports` (`commit/mod.rs:190-200`):
       - If `self.releases.lock().unwrap().is_empty()`, keep the existing fast path (immediately `self.reports.save(..., report.clone())`, zero extra Git work).
       - If `!self.releases.lock().unwrap().is_empty()`, do NOT short-circuit past comparison and do NOT simply assign `proven = B` and do NOT call `e.commit_moment()`. Instead run the existing bounded async `Side::read` (`Preparation` carrying `revisit: Some(report.clone())`, `before: self.reports.seen.as_deref()`, `moved: true`).
     - In `finish_report`, when `revisit` is `Some(saved_report)`:
       - On `Ok(mut side)`: call `side.finish(e)` (so `side.different` reflects current ledger vs target tree), revalidate `self.releases` against `input` (`revalidate(input)?`), call `merge(head, &side, vec![])` (merging zero new asks for a revisit, keeping only intents still present in `side.committed`, not in `side.different`, and not in `side.changed`, advancing `proven = Some(head)`), and wake `self.lint.replace(self.last.clone())` ONLY if surviving work remains AND `input.head.as_deref() == Some(head)`.
       - On `Err(_)`: do NOT advance `proven` and do NOT mutate `saved_report` (preserve cached report unchanged).
       - Call `self.reports.save(pool, e.worktree(), head, saved_report)` so the saved report is reused unchanged with no revived older `waiting` and no late `updated: true` for A.
     - Keep the 500 ms hook bound, generation fence, and zero new persistent keys.
  2. **Red-to-green tests (`tests/registration/commit/lint.rs`):** Add both required cases from `reviews/pre-wave11-032-323-r3.md`:
     - **Cached-revisit B5a:** Seed `A` (enabled, `case.js` `debugger;`) -> empty child `B` (caches `B`) -> `C` disabling lint & deleting `case.js` -> arm `ls-files` gate -> `git checkout --detach A` (`waiting.lint` holds `case.js`) -> while still gated, `git checkout --detach B` -> ungate -> assert `case.js: fail` (one transition), both release and committed maps populated, `wakeAt: null`, cached `B` report reused unchanged, no revived `A` wait or late `A` update.
     - **Cached-revisit mismatch control:** Same flow except cached target `B` has committed bytes for `case.js` that differ from disk (e.g., disk holds `A`'s bytes while `B` committed different bytes, or `B` deleted `case.js` while disk keeps `A`'s bytes) -> assert NO release, NO transition, and cached report reused unchanged.
- **Files owned (strictly 2 files!):**
  - `rust/crates/squeal-daemon/src/registration/analysis/commit/mod.rs`
  - `rust/crates/squeal-daemon/tests/registration/commit/lint.rs`
- **DO NOT TOUCH:** Any other file (`commit/lint.rs`, `analysis/lint.rs`, `analysis/mod.rs`, `squeal-engine/**`, `squeal-lint/**`, `squeal-scheduler/**`, `squeal-cli/**`, `src/`, `plugins/`, `Cargo.lock`, `docs/board/**`, live user stores, or `boat.dev`). Leave the non-blocking same-HEAD `commit->manual` note out of scope so R4 stays surgical.
- **Done when:** Both new cached-revisit tests fail before the fix (red) and pass after (green), all targeted tests (`commit::`, `journal::recovery::`, `faults::publication::commit_sync_does`, `hook_process` `commit::`) pass on BOTH Node 26.13.0 and Node 22.19.0, `cargo fmt --check`, both Clippy profiles (`default` + `--features daemon-allocator`), `cargo tree --locked -p squeal-cli`, and `pnpm run check:private` pass cleanly.
