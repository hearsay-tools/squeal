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

---

## WS3b — Proof-Preserving `Edit postToolBatch`, Incremental Keying/Withdrawal & Cross-Epoch `test_news` Reuse (2026-12-18)

- **Origin:** Human-approved (`askSeq: 4496`) follow-up after paired `boat.dev` benchmarks on `170b7c34bc` showed:
  - `ref` (500 files): Rust **92** vs TS **80** (+15%), `session.verdict.p50` **1,152 ms** vs **1,745 ms** (-34%), **0** long writes, but `hook.postToolBatch.p50` **502 ms** vs TS **130 ms**.
  - `wt-3 --post-stop-idle`: Rust **79** vs TS **72** (+9%), `session.verdict.p50` **1,143 ms** vs **1,660 ms** (-31%), `Stop +420s.rss` **76 MiB** (-89%), but `hook.postToolBatch.p50` **427 ms** (`p95: 1,041 ms`).
  - `size-l` (2,000 files, 14,000 checks): Rust `r1` and `r2` scored **85.5 / 85.5** vs TS **68 / 58** with **0 / 0** long writes and `verdict.p50` **1,667 / 1,964 ms** (-23%), while `r3` failed `Correctness` because 4 silent `Edit` `postToolBatch` hooks hit `2,011–2,023 ms` (`> 2,000 ms` hook timeout). In attempt 1 `r2`, shutdown also hit `Registration::close_timeout` (`2 s`) closing the 2,000-file Vitest host after 24/24 passing steps.
- **Evidence:** `docs/specifications/032-rust-core/research/size-l-profile-2026-12-18.md` (WS1 spans) + `170b7c34bc` scorecards.
- **Goal:** Cut synchronous `Edit` `postToolBatch` (and `preToolUse` / completion re-key) latency substantially across `size-l`, `ref`, and `wt-3` **without weakening** `Mode::Fresh`, `2/2/3` (`tests/service/fast/passes.rs::unchanged_hook_passes`), tests-first withdrawal ordering, read-only pre-mutation guard stage (`Connection::authorizer` + `PRAGMA query_only`, `DML RETURNING` safe), or any `001`/`005`/`011`/`019`/`032 D15` contract.

### Required Changes (All Proof-Preserving)

1. **Eliminate redundant second `full_pass` / `Write::Revision` and watch-race host restart on `Edit post`** (`registration/drive/refresh.rs:51-60`, `squeal-engine/src/assembly/{confirm,writer,drive}.rs`):
   - When `poll_confirm_inputs` observes a disk change (`!moved`, `check.withdraws(&self.ledger)`), `confirm.rs:112-114` already ran `full_pass(at)`, populated `self.pass = Some(check)`, and submitted `Write::Revision`. Currently `refresh.rs:56` calls `j.engine_mut().reconcile()`, forcing a redundant second `full_pass` + second `Write::Revision` immediately after `accept_pass` (and if an OS watch event races `confirm` for the same path, `writer.rs:287-288` hits `if !self.invalidations.is_empty() { self.restart = true; }`, restarting the Vitest host and discarding all 2,000 cached closures).
   - Drain already-queued watch events (`self.watch.drain(now)` / `self.deferred`, preserving any watch `lost` event and path hints) into the `confirm` pass so `confirm`'s single `full_pass` supersedes already-queued hints without queueing a second `reconcile` in `refresh.rs:56`, and do not set `self.restart = true` when a late duplicate watch hint produces no new change (`!pass.changed()` / empty `impact.invalidations`) or only duplicates already-pending identical invalidations before scan starts. Preserve `self.restart = true` whenever watch loss or two genuinely distinct undelivered changed passes occur, and never lose genuine post-confirm edits.
   - Keep `tests/service/fast/passes.rs::unchanged_hook_passes` (`2/2/3`) untouched and passing.

2. **Incremental `test_files` reuse in `Scan` when `invalidate` proves no relist or recreate** (`squeal-engine/src/assembly/scan{,.rs,/cache.rs}`):
   - Matching TS `src/core/scheduler/refinement.ts:158` (`011-493`), cache `files: Vec<TestFileRef>` in `scan::cache::Part` alongside `environments` and `closures`.
   - When `self.cache.contains_key(&self.part)` (which already requires strictly incremental `Change::Change` to non-config/non-gitignore/non-lockfile/non-`node_modules` files and no `edit.external()`) AND `invalidate` returns `reply.relist != Some(true) && reply.recreated_projects.is_empty()` AND `Affected` succeeds, skip calling `host.test_files()` and proceed directly to `host.environment()`.
   - If `!cache.matches(&envs)` (or `relist == Some(true)` or `!recreated_projects.is_empty()` or `Affected` rejects or non-incremental change), immediately discard the cached file list and run `host.test_files()` + full walk as before.
   - Verify all existing `squeal-engine` discovery/relist/edit tests pass and add a test proving incremental edit skips redundant `testFiles` while `relist: true`, `recreatedProjects`, add/delete, config edit, and changed `environment` all re-run `testFiles`.

3. **Pure-function incremental `Keying::refresh` memo** (`squeal-engine/src/keying/{mod,reads,plan,index}.rs`):
   - Add a pure-function per-file key memo inside `Keying` (NOT cleared when `Keying::invalidate()` rotates `self.live` to expire old `Index` `Weak<()>` handles; instead validate all inputs against the current `Plan` + `Ledger` + `Listing` before reusing any memoized `FileKey`).
   - Reuse a cached `FileKey` for `(project, test_path)` ONLY when project env/dependencies/installed/patches/policy/git-entry inputs, `file.paths`, `file.declared`, `file.runtime`, `file.closure.imports`, `file.closure.globs`, and every closure/runtime/declared path hash + directory listing hash match exactly, and `others` is `None` (or remote machine core & key match identically).
   - Ensure `closure: Box<[ClosurePath]>` and `ProjectKey.walk_files` remain freshly populated for `Inventory` capture before `release_closures()`.
   - Add differential tests proving **byte-for-byte identical** `Index` vs a cold `Keying::refresh` across single/multi-file edits, dependency edits, add/delete/rename, config/env/lockfile changes, directory listing moves, `.git` changes, `invalidate()`, and `others` remote keying.

4. **Targeted `Write::Revision` withdrawal & narrow `Write::Inventory` reclassification on safe incremental edits** (`squeal-engine/src/assembly/writer.rs`, `squeal-daemon/src/{journal/batch.rs,results/inventory.rs,inventory/mod.rs,writer/transaction.rs}`):
   - **Narrow `Write::Revision` withdrawal:**
     - Expose an optional narrow withdrawal list from `WorktreeEngine` for a pending `Write::Revision` ONLY when ALL hold: live non-tentative `Index` prior to this pass, no `self.restart`, no `batch.lost`, no `batch.force_withdrawal`, no `self.held()`, no `HEAD` move, no `pass.moved()` listing moves, `stage.touched().is_empty()`, every change in `stage.changes()` is strictly an in-place `Change` (`old_hash.is_some() && new_hash.is_some()`) satisfying `incremental(...)` (no add/delete/rename, no `squeal.config.json`, `.gitignore`, `node_modules`, `*.config.*`, `tsconfig*`/`jsconfig*`, `package.json`, or lockfiles), `batch.impact` is `Some(impact)` with zero patch-affected projects and zero `listing_readers`.
     - Conservatively include in the narrow withdrawal set every file in `impact.affected` PLUS any file whose closure is uncertain (`imports.is_none()`, non-empty `unmade`, non-empty `dynamic` imports, or `incomplete`/globs); if the resulting set exceeds 25% of files, fall back to full-root withdrawal (`None`).
     - In `journal/batch.rs` (`Write::Revision`), verify inside the Main transaction that `crate::inventory::stamp(tx)? == self.stamp` (no peer shared-input growth since `self.stamp`) before calling `results::invalidate_files(tx, &id, &files)`. On ANY peer growth or non-incremental condition, run full `results::invalidate(tx, &id, None)` unchanged.
   - **Narrow `Write::Inventory` reclassification:**
     - Keep `results::reclassify(tx, worktree, delisted)` **100% full** for direct callers (`inventory::tests::scale`, `bulk_restore_uses_exact_sqlite_ids_and_rejects_a_damaged_sibling`, etc.).
     - Add a writer-fenced narrow reclassification path used by `Journal` (`Write::Inventory`) ONLY when `PRAGMA data_version` has not changed since the last verified Main-writer commit, no non-journal/arbitrary writer mutated `known_states` or `test_file_keys` for this worktree, no peer growth or peer withdrawal occurred (`growth.before == growth.after`), `retained` is empty (or included in the changed set), and `Inventory::replace` identifies the exact `TestFileRef`s whose `test_file_keys.key` changed (including `NULL -> Some(k)`), whose `pending` was non-NULL, or that were added/delisted. For untouched files whose `key` remained `Some(k) == next.key`, `pending` was `NULL`, and `known_states` was already verified current under this fenced lineage, skip witness re-verification and `known_states` rewrites.
     - On ANY external `PRAGMA data_version` bump, arbitrary writer mutation, peer growth/withdrawal, full invalidation, or rollback/uncertainty, fall back to full `results::reclassify(tx, &id, &removed)`.
   - Add differential parity tests proving exact SQLite state equality (`test_file_keys`, `known_states`, `checks`, `meta`) vs full `invalidate(..., None)` + full `reclassify(...)`, plus adversarial tests for external SQL tampering (`PRAGMA data_version`), peer growth between revision and inventory, broken config, add/delete/rename, dynamic/incomplete closure, and rollback/retry.

5. **Cross-epoch incremental `test_news` & `context::Inventory` reuse** (`squeal-daemon/src/{test_news/**,context/**,writer/transaction.rs}`):
   - Maintain a Main-writer-owned cross-epoch cache (fenced by `PRAGMA data_version` + tracked Main writer commits, strictly respecting the read-only pre-mutation guard stage `Connection::authorizer` + `PRAGMA query_only` and open `DML RETURNING` cursor safety from WS3!):
     - On `settlement`-only commits (`consumer_views` / `view-mark:*` / `consumers` writes): mark **0** test files dirty (reuse all cached per-file collected rows, witnesses, and `context::Inventory`; only re-read the consumer's `consumer_views` + `meta` marks + `revisions` max).
     - On narrow `Write::Revision`, `Write::Inventory`, or `Write::Results` commits: mark ONLY the touched `TestFileRef`s dirty (and refresh/invalidate `context::Inventory` only when needed).
     - On ANY arbitrary writer job (`Job::new` outside tracked narrow commits), full invalidation, external `PRAGMA data_version` change, or transaction rollback: clear the cross-epoch cache completely so the next read runs a full cold scan.
   - Guarantee **exact 32-byte `Guard::digest` parity** with cold `test_news::scan(tx, pin, proof)` and `proof::digest(tx, pin)` (e.g., cache per-file collected rows + pre-encoded `Budget` row-feed chunks + verified history witnesses in SQLite binary `(project, path)` order, refresh only dirty files from SQLite, and feed the exact same byte sequence into `Budget`).
   - Add differential parity & adversarial tests: settlement-only cross-epoch reuse, narrow Revision/Inventory/Results cross-epoch patching, external SQL connection write (`PRAGMA data_version`), arbitrary `Job::new` mutation, `DML RETURNING` open cursor inside guarded tx, peer growth/rekeying, and `Guard::revalidate` + `same_digest` exact parity against cold scans.

6. **Raise default `Registration::close_timeout` from `2 s` to `5 s`** (`squeal-engine/src/assembly/mod.rs:84`):
   - Keep all explicit test overrides (e.g., `lifetime.rs` `100 ms`) intact.

### Ownership & Constraints
- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/{mod,confirm,drive,writer,scan}.rs` and `rust/crates/squeal-engine/src/assembly/scan/cache.rs`
  - `rust/crates/squeal-engine/src/keying/{mod,reads,plan,index}.rs`
  - `rust/crates/squeal-engine/tests/**`
  - `rust/crates/squeal-daemon/src/registration/drive/refresh.rs`
  - `rust/crates/squeal-daemon/src/journal/batch.rs`
  - `rust/crates/squeal-daemon/src/results/inventory.rs`
  - `rust/crates/squeal-daemon/src/inventory/mod.rs`
  - `rust/crates/squeal-daemon/src/test_news/**`
  - `rust/crates/squeal-daemon/src/context/**`
  - `rust/crates/squeal-daemon/src/writer/{mod,transaction}.rs` and `rust/crates/squeal-daemon/src/settlement/**` (only to tag settlement-only commits for cross-epoch cache hygiene, without weakening any guard or authorizer check!)
  - Existing `rust/crates/squeal-daemon/tests/**` modules (DO NOT touch `tests/service/fast/passes.rs` — it is a protected invariant!)
- **Hard prohibitions:** Do NOT edit root `src/`, `plugins/`, `Cargo.lock`, `Cargo.toml`, `squeal-cli/**`, `docs/board/**`, or `tests/service/fast/passes.rs`. Preserve `unsafe_code = "deny"`, zero `openssl-sys`/`native-tls`/`aws-lc-rs`/`tokio`/`reqwest`/`hyper`, zero live user store writes, zero `boat.dev` runs, and zero private paths (`pnpm run check:private`). Always run Cargo from inside `rust/`.
- **Verification (both Node 26.13.0 and Node 22.19.0, plus both `--features daemon-allocator` and default):**
  - `cd rust && ~/.cargo/bin/cargo fmt --check`
  - `cd rust && ~/.cargo/bin/cargo clippy --locked --workspace --all-targets -- -D warnings`
  - `cd rust && ~/.cargo/bin/cargo clippy --locked --workspace --all-targets --features daemon-allocator -- -D warnings`
  - `cd rust && ~/.cargo/bin/cargo tree --locked -p squeal-cli` (zero `squeal-daemon` / `squeal-engine`)
  - `pnpm run check:private`
  - Targeted tests on BOTH Node 26.13.0 (primary) / 22.19.0 (peer) AND reverse order:
    - `squeal-engine`: keying, discovery/relist, confirm/passes, and new differential tests
    - `squeal-daemon`: `test_news` (lib + parity + guarded), `inventory::tests::inventory_replay_is_quiet_and_exact`, `inventory::tests::scale::bulk_restore_uses_exact_sqlite_ids_and_rejects_a_damaged_sibling`, `tests/service/fast/passes.rs::unchanged_hook_passes` (`--include-ignored`), `journal::revision::`, `journal::recovery::`, `journal::visibility::`, `journal::peers::`, `results::`, `hooks_and_settlement`, `store_and_engine` (relevant filters), and all new WS3b differential/adversarial tests.
  - Also run release micro-check `cd rust && ~/.cargo/bin/cargo test --locked --release -p squeal-daemon --lib inventory::tests::size_l -- --ignored --nocapture` to verify the 2,000-file scale hold stays well below 150 ms.
  - Read `squeal status --wait 60000 <changed-paths>` before finishing.
- **Done when:** Clean commit(s) covering items 1–6 with red→green proof for the new regression/differential tests, all verification gates passing on both Node 26.13.0 and 22.19.0, `unchanged_hook_passes` (`2/2/3`) untouched and green, and concise handoff summary.

---

## WS3b Repair R1 — Close B1, B2, B3 & S1 from `reviews/pre-wave11-ws3b.md` (2026-12-18)

- **Review file:** `docs/specifications/032-rust-core/reviews/pre-wave11-ws3b.md` (`d5f8ef3f8d`, FAIL on `c2998d5d82`).
- **CI evidence on `c2998d5d82`:** `Rust` `50372753866` (3/3 PASS), `Private material` `50372753849` (PASS), `Rust parity` `50372753813` (5/6 shards PASS; `CLI parity and engine` failed only the 4 `assembly::cancel::terminal` tests from B2).

### Required Fixes (Red → Green for Every Finding)

1. **B1 — Require positive settings/install/producer proof before permitting narrow withdrawal (`squeal-engine/src/assembly/{writer,confirm,drive,quiet}.rs`, `squeal-daemon/tests/journal/revision.rs`):**
   - `stage` / `observe` currently allows a narrow withdrawal subset on numbered watch/reconcile/completion passes without proving the installed environment (`environment_moved()`, `check_project_nodes()`, and ignored install/patch inputs) is unchanged. Editing an ignored `patches/a.patch` alongside `x.test.mjs` left 7 stale sibling `known_states` rows `current` between Revision and Inventory.
   - Fix: Require a positive settings/install/producer comparison for that observation (outside SQL) before emitting a narrow withdrawal subset on ANY path (watch, forced reconcile, confirm, completion). Fall back to whole-root withdrawal (`None`) on any drift or missing proof.
   - Add the combined `journal::revision` reproducer (ignored `patches/a.patch` + tracked `x.test.mjs` edit across 8 files): assert durable whole-root withdrawal BEFORE Inventory (including when discovery cannot finish), then verify Inventory + retry.

2. **B2 — Separate cancellation/receipt deadline (`2 s`) from normal host retirement/shutdown (`5 s`) (`squeal-engine/src/assembly/{mod,drive,host/routed,host/worker/retirement,run/{flight,launch,poll}}.rs`, `squeal-engine/tests/assembly{,.rs,/remote/routing/passes.rs}`):**
   - Raising `Registration::close_timeout` to `5 s` also raised cancellation/receipt deadlines (`drive.rs:170`, `run/flight.rs:63,98`, `run/poll.rs:32`, `run/launch.rs:143`, `host/routed.rs:79`), regressing all 4 `assembly::cancel::terminal` tests (`crash_before_missing_receipt`, `stalled_after_failure`, `routed_vitest_stop_during_pass_teardown`, `split_local_stop_during_pass_teardown`) on both Node orders and CI `50372753813`.
   - Fix: Keep `5 s` for normal host close/retirement (so closing a 2,000-file Vitest host after broad runs never times out at `2 s`), while keeping cancellation/receipt wait at `2 s` (respecting shorter explicit overrides like `lifetime.rs` `100 ms`). Restore `tests/assembly/remote/routing/passes.rs` to test the `2 s` cancel/close deadline rather than chasing a `5 s` virtual clock, and test both sides of the deadline for local and routed calls. Do NOT weaken `cancel/terminal.rs` assertions (`Lost` must stay `Lost`).

3. **B3 — Restrict `Effect::Settlement` strictly to proven `consumer_views` / `view-mark:*` / `consumers` writes (`squeal-daemon/src/{settlement/{mod,turn,bundle}.rs,receipts/submission.rs,writer/mod.rs,test_news/parity.rs}`):**
   - `settlement/turn.rs:212-216` passed `true` for every `Action` (including `RecordWait` writing `stop-wait:*`, `CountHold`/`ResetPrompt` writing `turn:*`/`dev.consumer-turn:*`) and `settlement/mod.rs:135-144` checked only `cleanup.is_none()` even when `Bundle` patches mutate `dev.consumer-turn:*` or prune `rekeyed.*`.
   - Fix: Classify the actual effect at the mutation boundary — tag `Effect::Settlement` ONLY for proven `consumer_views`, `view-mark:*`, and `consumers` contact/view writes (e.g. `Action::Seen` and bundles with zero cleanup, zero turn mutation, and zero non-view/mark slot patches). Default to `Effect::Unknown` for `RecordWait`, `ResetPrompt`, `CountHold`, turn changes, mutable slot patches, cleanup, and unclassified work.
   - Add tests exercising real `Action` and `Bundle` jobs (checking BOTH next-read fetch count AND 32-byte digest / guard parity against cold reads, including two consumers, peer healing/rekey, retired and setup identities, and over-budget input).

4. **S1 — Discard cross-epoch cache effects when writer schema trust is unavailable (`squeal-daemon/src/writer/transaction.rs`, `squeal-daemon/src/test_news/parity.rs`):**
   - When `temp_schema_version` is nonzero / writer schema trust is unavailable, discard cross-epoch `Effect` carryover completely (do not seed or carry forward a successor snapshot from `Effect::Settlement` or narrow `Results`/`Inventory`/`Revision`).
   - Extend `uncounted_schema_change_cannot_reuse_guard` (and add the `review_temp_schema_uncertain` scenario: TEMP trigger on `main.consumers` + real `pin.touch` settlement + subsequent snapshot) proving cold-read agreement on both `test_news` and 32-byte `Guard::digest`.

### Ownership & Verification
- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/{mod,confirm,drive,quiet,writer}.rs`, `rust/crates/squeal-engine/src/assembly/host/{routed,worker/retirement}.rs`, `rust/crates/squeal-engine/src/assembly/run/{flight,launch,poll}.rs`
  - `rust/crates/squeal-engine/tests/assembly{,.rs,/remote/routing/passes.rs}` (DO NOT weaken `cancel/terminal.rs`!)
  - `rust/crates/squeal-daemon/src/settlement/{mod,turn,bundle}.rs`, `rust/crates/squeal-daemon/src/receipts/submission.rs`, `rust/crates/squeal-daemon/src/writer/{mod,transaction}.rs`, `rust/crates/squeal-daemon/src/journal/batch.rs`, `rust/crates/squeal-daemon/src/test_news/{cache,parity}.rs`, `rust/crates/squeal-daemon/src/test_news/parity/**`
  - `rust/crates/squeal-daemon/tests/journal/revision.rs`
- **Hard prohibitions:** Do NOT edit `src/`, `plugins/`, `Cargo.toml`, `Cargo.lock`, `squeal-cli/**`, `docs/board/**`, `tests/service/fast/passes.rs`, or weaken `tests/assembly/cancel/terminal.rs`. Always run Cargo from inside `rust/`.
- **Verification (both Node 26.13.0/22.19.0 orders, both default and `--features daemon-allocator`):**
  - `cd rust && ~/.cargo/bin/cargo fmt --check`
  - `cd rust && ~/.cargo/bin/cargo clippy --locked --workspace --all-targets -- -D warnings`
  - `cd rust && ~/.cargo/bin/cargo clippy --locked --workspace --all-targets --features daemon-allocator -- -D warnings`
  - `cd rust && ~/.cargo/bin/cargo tree --locked -p squeal-cli` (zero `squeal-daemon` / `squeal-engine`)
  - `pnpm run check:private`
  - FULL `squeal-engine --test assembly -- --include-ignored` (all 199+ cases, including all 4 `cancel::terminal` tests!) and `--test keying -- --include-ignored` on BOTH Node orders
  - `squeal-daemon` targeted lib/hooks_and_settlement/store_and_engine tests (both default + allocator) + protected `unchanged_hook_passes` (`2/2/3`) on BOTH Node orders
  - Release micro-check: `cd rust && ~/.cargo/bin/cargo test --locked --release -p squeal-daemon --lib inventory::tests::size_l -- --ignored --nocapture` (< 150 ms)
  - Read `squeal status --wait 60000 <changed-paths>`.
- **Done when:** All 4 findings (B1, B2, B3, S1) are proven red→green in clean commits, all 199+ `squeal-engine --test assembly` tests pass on both Node orders, all daemon + protected `2/2/3` + release `size_l` + fmt/Clippy/CLI-tree/private gates pass cleanly.

---

## WS3b Repair R2 — Close Residual B1 Install-Drift Window (2026-12-18)

- **Authorization:** Human approved `(Recommended) Surgical B1 repair + R3 re-review` (`askSeq: 5893`).
- **Review file:** `docs/specifications/032-rust-core/reviews/pre-wave11-ws3b-r2.md` (`110fabcf21`, FAIL on residual B1 only; B2, B3, S1 closed; Attempt-1 CI green on `fe65c0b538`).
- **Exact defect:** `squeal-engine/src/assembly/quiet.rs:168-189` checks only `installed_dependencies(...).fingerprint` before permitting a narrow `Write::Revision` withdrawal. Two ignored-install edits preserve the lockfile fingerprint while changing sibling test keys between Revision and Inventory:
  1. **pnpm:** changing `node_modules/.modules.yaml` `nodeLinker` from `isolated` to `hoisted` toggles the pnpm graph with an identical normalized lock fingerprint (`squeal-keys/src/packages/pnpm/mod.rs:32-51,88-100`).
  2. **npm:** overwriting `node_modules/p/index.js` in place (adding `require('node:child_process')`) switches sibling dependency segments to `whole:<fingerprint>` via package code scanning (`packages/segments.rs:109-130`, `packages/scans.rs:27-61`).

### Required Fix (Red → Green, Proof-Preserving & Fast on `size-l`)

1. **Replay the installed part of keying outside SQL before permitting narrow withdrawal (`squeal-engine/src/assembly/{quiet,writer,confirm,plan}.rs`, `squeal-engine/src/keying/{mod,index,reads/build}.rs`):**
   - Retain the published runner package observations (and per-file package-import references / dependency segments) on the live `Index` / `ProjectKey` / `FileKey` (or `scan::cache::Part`) so before granting a narrow withdrawal subset (across watch, forced reconcile, confirm, AND completion paths), we replay the installed-dependencies part of keying with a fresh `DiskInstall` source per project:
     - Compare the effective environment install input (`environment.descriptor` / `installed` / graph mode) AND every retained file's dependency segment against the published `Index`.
     - Call `DiskInstall::finish()` after the lazy package scans so any late/concurrent read failure or incomplete scan fails closed!
     - Deny the narrow subset (fall back to whole-root withdrawal `None`) on ANY missing evidence, drift, scan error, or unproven install.
   - **Performance requirement on `size-l` (2,000 test files):** Reuse one `DiskInstall` (and its per-package scan cache) per project across all 2,000 files so package files in `node_modules/` are scanned at most once per unique imported package (NOT 2,000 times!). Confirm the check adds negligible overhead (< a few ms) when 2,000 files share the same project packages.
   - Keep the existing key encoding, scope checks, in-transaction growth stamp check, and all B2/B3/S1 fixes completely intact.

2. **Red → Green tests (`squeal-daemon/tests/journal/revision.rs`, plus unit/engine test in `squeal-engine/tests/`):**
   - Reproduce BOTH exact R2 variants red BEFORE the fix, then green AFTER the fix, for BOTH `reconcile` AND `confirm_inputs`:
     1. **pnpm `.modules.yaml` (`isolated` → `hoisted`) + `x.test.mjs` edit** across 8 files (`0.test.mjs..6.test.mjs` + `x.test.mjs`): assert `(count(key), current file states)` drops `(8,8) → (0,0)` immediately after Revision (BEFORE discovery), including when discovery fails (`broken config`), restart, Inventory rollback/retry, and final key parity.
     2. **npm in-place `node_modules/p/index.js` (`module.exports = 1;` → `require('node:child_process'); module.exports = 2;`) + `x.test.mjs` edit** across 8 files importing `'p'`: assert `(8,8) → (0,0)` immediately after Revision (BEFORE discovery), including failed discovery, restart, Inventory rollback/retry, and final key parity.
   - Retain and verify the positive narrow-withdrawal control (unchanged install + single tracked edit still narrows to 1/8 files!).

### Ownership & Verification
- **Owned files (surgical):**
  - `rust/crates/squeal-engine/src/assembly/{quiet,writer,confirm,plan}.rs`
  - `rust/crates/squeal-engine/src/keying/{mod,index,reads.rs,reads/build.rs,reads/memo.rs}`
  - `rust/crates/squeal-engine/tests/{assembly.rs,keying.rs}`
  - `rust/crates/squeal-daemon/tests/journal/revision.rs`
- **Hard prohibitions:** Do NOT touch `src/`, `plugins/`, `Cargo.toml`, `Cargo.lock`, `squeal-cli/**`, `docs/board/**`, `tests/service/fast/passes.rs`, `tests/assembly/cancel/terminal.rs`, or any `squeal-daemon/src/**` files (unless you explicitly ask the coordinator first). NO `boat.dev` runs, NO benchmarks, NO full project suite. Always run Cargo from inside `rust/`.
- **Verification (bounded 2-job / 2-test-thread, BOTH Node 26.13.0/22.19.0 orders):**
  - `cd rust && ~/.cargo/bin/cargo fmt --check`
  - `cd rust && ~/.cargo/bin/cargo clippy --locked --workspace --all-targets -- -D warnings`
  - `cd rust && ~/.cargo/bin/cargo clippy --locked --workspace --all-targets --features daemon-allocator -- -D warnings`
  - `cd rust && ~/.cargo/bin/cargo tree --locked -p squeal-cli` (zero `squeal-daemon` / `squeal-engine`)
  - `pnpm run check:private`
  - `squeal-engine --lib keying::`, `--test keying -- --include-ignored`, `--test assembly -- --include-ignored` (all 200+ cases green!) on BOTH Node orders
  - `squeal-daemon` targeted tests (both default + `--features daemon-allocator`): `--test store_and_engine -- --include-ignored journal::revision:: inventory:: results:: confirmation::`, `--lib unchanged_hook_passes -- --include-ignored --nocapture` (`2/2/3`, allocator) on BOTH Node orders
  - Read `squeal status --wait 60000 <changed-paths>`.
- **Done when:** Both B1 variants (pnpm `.modules.yaml` and npm `node_modules/p/index.js`, reconcile + confirm, including discovery failure & rollback/retry) and the positive narrow control are proven red→green in clean commits, and all verification gates pass on both Node orders.

---

## WS3b Repair R3 — Close Manifest-Import & Dangling-Symlink Lazy-Scan Veto (2026-12-18)

- **Authorization:** Human explicitly authorized coordinator to make the call on any further review FAIL and drive through landing & benchmarks (2026-12-18 22:00 CET).
- **Review file:** `docs/specifications/032-rust-core/reviews/pre-wave11-ws3b-r3.md` (`c1e2566088`, FAIL on two small residual B1 gaps only; both exact R2 variants, B2, B3, S1, and all 3 CI workflows passed on `1c409725b2`).
- **Two exact gaps to close (`rust/crates/squeal-engine/src/keying/{reads.rs,reads/build.rs}`):**
  1. **Manifest-import ordering hole (`Scans.locations`):** When any file's published imports include a manifest lookup (`PackageImport.manifest == true`), its dependency segment opacity can change if an earlier edited file adds a runtime import of that package alongside an ignored opacity change. **Fix:** Fail closed (decline narrow withdrawal -> whole-root `None`) whenever any published file in the project has a manifest import (`PackageImport.manifest == true`). Keep the runtime-only fast path and 2,000-file coalescing intact.
  2. **Dangling symlink / missing lazy scan veto:** `DiskInstall` permits `NotFound` during optional lock discovery, and `packages/scans.rs` consumes `NotFound` during lazy scans, so renaming `.real` → `.gone` behind `node_modules/p -> .real` passed `finish() == Ok(())` with equal opaque bytes. **Fix:** After `installed_dependencies(...)` returns (before running `dependency_keys` / lazy scans), wrap the `DiskInstall` in a replay-only `InstallSource` wrapper (or toggle a strict-scan flag on the replay wrapper) that latches ANY `Err` (including `NotFound` / `ENOENT`) from `entries(...)` or file/text reads during `dependency_keys`, and reject the replay proof even when the opaque segment bytes match!

### Red → Green Tests (`rust/crates/squeal-daemon/tests/journal/revision.rs`, `rust/crates/squeal-engine/tests/assembly.rs`)
1. **Tracked manifest-import + runtime-import + opacity reproducer:** `y0..y6.test.mjs` with `import pkg from 'p/package.json' with {type:'json'}; PASS`, `x.test.mjs` edited from `PASS` to `import 'p'; PASS` alongside `p/index.js` adding `require('node:child_process')`. Test BOTH `reconcile` and `confirm_inputs`, with broken config discovery failure, Inventory rollback/retry, and cold key parity — assert `(0,0)` immediately after Revision (before discovery) and through rollback!
2. **Dangling npm symlink reproducer:** `node_modules/p -> .real` (initially opaque), rename `.real` → `.gone` + tracked comment edit on `x.test.mjs`, assert `(0,0)` immediately after Revision (before discovery) and through rollback!
3. **Keep existing positive 1/8 narrow-withdrawal control green** (ordinary runtime imports with unchanged install still narrow to `1/8` and collapse 2,000 identical runtime lookups to 1 replay).

### Ownership & Verification
- **Owned files (ultra-surgical):**
  - `rust/crates/squeal-engine/src/keying/{reads.rs,reads/build.rs}`
  - `rust/crates/squeal-engine/tests/assembly.rs`
  - `rust/crates/squeal-daemon/tests/journal/revision.rs`
- **Hard prohibitions:** Do NOT edit any other files without asking first (`src/`, `plugins/`, `Cargo.toml`, `Cargo.lock`, `squeal-cli/**`, `docs/board/**`, `tests/service/fast/passes.rs`, `tests/assembly/cancel/terminal.rs`, `squeal-daemon/src/**`). NO `boat.dev` runs, NO benchmarks, NO full project suite. Use bounded `CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=2 CARGO_PROFILE_DEV_DEBUG=0` from inside `rust/`.
- **Verification (BOTH Node 26.13.0/22.19.0 orders):**
  - `cargo fmt --check`, both Clippy profiles (`default` and `--features daemon-allocator`), `cargo tree --locked -p squeal-cli` (zero engine/daemon), `pnpm run check:private`
  - `squeal-engine`: `--lib keying::`, `--test keying -- --include-ignored`, `--test assembly -- --include-ignored` (all 201+ cases green!)
  - `squeal-daemon` (both default + `--features daemon-allocator`): `--test store_and_engine -- --include-ignored journal::revision:: inventory:: results:: confirmation::`, plus protected `unchanged_hook_passes` (`2/2/3`, allocator)
  - Read `squeal status --wait 60000 <changed-paths>`.
- **Done when:** Both new tests reproduce red then pass green in clean commits, and all verification gates pass on both Node orders.
