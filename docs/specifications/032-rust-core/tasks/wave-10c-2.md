# Wave 10 Slice 10c-2: Private Bench Bridge, Paired Rust-vs-TS Harness, boat.dev Execution & Wave 10 Closeout (`032-319`..`032-322`)

Grounded in `docs/specifications/032-rust-core/research/wave-10-bench-design.md` Sections 2 through 4, `docs/specifications/032-rust-core/research/wave-10b-host-evidence.md`, `bench/README.md`, and `docs/specifications/032-rust-core/spec.md` (D2, D8, D12, D14, D15).

## Hard Guardrails (Apply to ALL Workers)
- **ZERO edits** to TypeScript `src/` or `plugins/*/dist/`.
- **ZERO writes** to live user stores or `~/.squeal` (all Rust daemon runs use explicit initialized `<common>/squeal-dev` scratch namespaces).
- **Keep `squeal-cli` decoupled** from `squeal-daemon`, `squeal-engine`, `squeal-code-pass`, and `squeal-lint` (Wave 7q D2). `squeal-status` stays read-only and never imports `squeal-daemon`.
- **Keep pure-Rust TLS** (`rustls` + `ring` + macOS `security-framework`; zero `openssl-sys`, `native-tls`, `aws-lc-rs`, `tokio`, `reqwest`, `hyper`).
- **Keep `unsafe_code = "deny"`** and **ZERO new top-level `tests/*.rs` binaries** in Rust crates.
- **NEVER run `bench/` on this shared host or the lab VM!** `032-320` proves the harness with unit tests in `test/bench/` only; actual boat.dev execution belongs exclusively to `032-321` via `bench/boat-run.sh`.
- **Use `-j 2` with `~/.cargo/bin/cargo`** on this shared host. No local full Vitest suite.

---

## Shared CLI & JSON Contract Between `032-319` (`squeal-dev`) and `032-320` (`bench/`)

Both workers implement against this exact contract so integration is conflict-free:

### 1. Existing `squeal-dev` subcommands (kept unchanged in argv/compat, enriched in telemetry)
- `squeal-dev init <anchor>` -> `{"clone":"<id>"}`
- `squeal-dev ensure <anchor>` -> `{"server":"<incarnation>","launched":"scope"|"setsid"|null}`
- `squeal-dev ping <anchor>` -> `{"server":...,"lifecycle":...,"version":...,"clone":...}`
- `squeal-dev register <anchor> <server> <root> <home> <git> <node> <bundle> [old]` (NUL-delimited allowlisted env on stdin) -> `{"registration":"<id>","observation":{...},...}`
- `squeal-dev unregister <anchor> <server> <root> <id>`
- `squeal-dev hook --scratch <settings.json> claude-code <session-start|pre-tool-use|post-tool-batch|stop>`
- `squeal-dev stats <anchor> <server>`:
  - Keeps existing top-level fields (`pid`, `writers: { main, code, lint }`, `registrations`, etc.).
  - Enriches each writer (`main`, `code`, `lint`) with:
    - existing `submitted`, `commits`, `failures`, `ambiguous`, `full`, `fences`, `waitUs` (including fence waits), `busyUs`, `busyAttempts`, `shrinks`, `checkpointBusy`, `maintenanceErrors`, `depth`, `peakDepth`, `active`, `idle`, `closed`
    - NEW: `committedChanges` (cumulative SQLite row changes across commits, distinguishing no-op commits from data writes), `maxHoldUs`, `holdsOver250ms` (total count of tx held > 250 ms from lock acquisition through commit/rollback), and `recentHolds` (bounded recent vec of `{ kind, root, mode, holdUs, changes, rollback }` for holds > 250 ms).
  - Enriches each registration entry in `stats` (and `status`) with:
    - `hostPids`: array of currently live runner-host / lint-worker / coverage-mapper PIDs owned by that registration.
    - `trace`: monotonic ms timestamps relative to daemon startup (`registeredMs`, `firstInventoryAckMs`, `firstPublicationMs`, `firstResultCommitMs`, `firstFreshVisibilityMs`, each `null` until reached) plus `inheritedFiles` and `executedFiles` counts.
- `squeal-dev shutdown <anchor> <server>`:
  - Unregisters/stops cleanly and returns a final JSON payload including `drained: true` and `writers: { main, code, lint }` final post-drain stats snapshot so the harness captures exact final commit/busy/hold totals right before daemon exit.

### 2. NEW `squeal-dev` private benchmark subcommands (`032-319`)
All use the explicitly initialized `<anchor>` scratch namespace (NEVER live `.git/squeal` or `~/.squeal`):

1. **`squeal-dev bench-run <anchor> <server> <root> <reg_id> --all --wait [--timeout-ms <ms>] [--settle-analysis]`**
   - Private equivalent of `squeal run --all --wait`.
   - Forces a fresh owner checkpoint over ALL current test file keys of `<reg_id>` (not Stop group admission, not capped at 1024 request pairs). Promotes and runs all missing/stale keys, rechecks after every rekey/commit until all current keys have current results (and when `--settle-analysis` is passed, waits for enabled `code` and `lint` analysis passes on that revision to settle too) or `--timeout-ms` (default 600,000 ms, capped cleanly) expires.
   - Prints JSON on stdout: `{ "ok": bool, "timedOut": bool, "revision": i64, "total": u64, "passed": u64, "failed": u64, "unknown": u64, "inherited": u64, "executed": u64, "waitedMs": u64, "code": { ... }, "lint": { ... } }`.
   - Exit codes matching `squeal run --all --wait`: `0` (all current keys settled with 0 fail, 0 unknown, and analysis settled if requested with 0 problem/unknown), `1` (at least one test/analysis failure), `3` (timeout, unknown, or unavailable).

2. **`squeal-dev bench-status <anchor> <server> <root> <reg_id> [--json] [--wait <ms>] [--] [file...]`**
   - Private equivalent of `squeal status`, `squeal status --json`, and `squeal status --wait <ms> <file...> --json`.
   - Reads the initialized scratch databases (`<common>/squeal-dev/{store,code,lint}.sqlite`) via shared `squeal-status` readers/renderers (add a clean checked scratch-open helper in `squeal-status` without importing `squeal-daemon` into `squeal-cli`!) combined with live daemon presence/state.
   - Pathless without `--wait`: outputs D9 status JSON (`--json`) or rendered text (`squeal-text`), with exit codes `0` (clean pass) / `1` (failure) / `3` (unavailable/unknown).
   - With `--wait <ms>` (and optional file paths): syncs revision (`refresh`), selects affected test closures and named lint for the given files (or all files when none given), promotes missing/stale files through the daemon, and rechecks current keys after every commit/rekey until settled or `<ms>` expires. Never treats quiet history as current!
   - `--wait <ms> --json` outputs JSON containing the fields `bench/session.mjs` checks: `{ "selection": { "files": [...], "tests": [...], "lint": [...] }, "wait": { "outcome": "settled"|"timeout"|"stale"|"unavailable", "result": "pass"|"fail"|"unknown", "waitedMs": u64 }, "status": <D9 status snapshot> }`, with exit code `0` (settled pass), `1` (settled fail), `3` (timeout / unknown / stale / unavailable).

---

## Sub-batch 10c-2a (2 Disjoint Parallel Workers, Codex `gpt-6.3-astra` `high`)

### Worker A: `032-319` (`squeal-dev` benchmark bridge & telemetry)
- **Owned files:**
  - `rust/crates/squeal-status/src/**` (read-only scratch-open entry point; MUST NOT import `squeal-daemon`)
  - `rust/crates/squeal-daemon/src/bin/squeal-dev.rs`
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/**`
  - `rust/crates/squeal-daemon/src/socket/**`
  - `rust/crates/squeal-daemon/src/service/**`
  - `rust/crates/squeal-daemon/src/registration/**`
  - `rust/crates/squeal-daemon/src/writer/**`
  - `rust/crates/squeal-daemon/tests/daemon_service/**`
  - `rust/crates/squeal-daemon/tests/hook_process/**`
- **Deliverables:**
  1. Implement `bench-run` (all-keys owner checkpoint with rekey loop, optional `--settle-analysis`, 0/1/3 exits) and `bench-status` (shared `squeal-status` scratch readers, affected-closure selection + promotion + current-key recheck on `--wait`, D9 JSON & text rendering, 0/1/3 exits) in `squeal-dev` and daemon socket/service.
  2. Add monotonic registration trace milestones (`registeredMs`, `firstInventoryAckMs`, `firstPublicationMs`, `firstResultCommitMs`, `firstFreshVisibilityMs`, `inheritedFiles`, `executedFiles`), live `hostPids` in `stats`, and writer telemetry (`committedChanges`, `maxHoldUs`, `holdsOver250ms`, `recentHolds`, final post-drain `writers` snapshot returned by `shutdown`).
  3. Add focused integration tests in existing `daemon_service` and `hook_process` binaries (ZERO new top-level `tests/*.rs` binaries!) covering:
     - `bench-run --all --wait` cold pass, fail (exit 1), timeout/unknown (exit 3), and `--settle-analysis` with code + oxlint
     - `bench-status` pathless text + JSON, `--wait <ms> <file> --json` affected selection, stale-history refusal (never treats quiet history as current), fail -> fix recovery, and scratch isolation (zero writes to `.git/squeal` or `~/.squeal`)
     - Writer telemetry (`committedChanges`, `holdsOver250ms`, `waitUs` including fences, `busyAttempts`, final `shutdown` drain snapshot) and registration monotonic trace + `inheritedFiles` vs `executedFiles` on a warm peer join.
  4. Verify on BOTH Node 26.13.0 and Node 22.19.0:
     - `cargo fmt --check`
     - `cargo tree --locked -p squeal-cli` (confirm ZERO `squeal-daemon`/`squeal-engine`/`squeal-code-pass`/`squeal-lint`/`openssl`/`native-tls`/`aws-lc-rs`/`tokio`/`reqwest`/`hyper`)
     - `cargo clippy --locked -j 2 --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`
     - `cargo test --locked -j 2 -p squeal-status -- --test-threads=1`
     - Targeted `squeal-daemon` tests in `daemon_service` and `hook_process` (and `store_and_engine --ignored analysis::`).

### Worker B: `032-320` (Paired Rust-vs-TS `bench/` harness, fair measurement & Oxlint profile)
- **Owned files:**
  - `bench/**` (excluding `bench/results/**`)
  - `test/bench/**`
- **Deliverables:**
  1. **Opt-in Rust-vs-TS paired execution (`bench/boat-run.sh`, `bench/run-all.mjs`, `bench/run-cell.mjs`, `bench/session.mjs`, `bench/gen-project.mjs`, `bench/lib.mjs`):**
     - Keep existing TS-vs-TS `--ref` behavior and all existing `test/bench/*.test.ts` tests 100% intact.
     - Add opt-in `--rust [<git-ref>]` (default `.`) and `--profile <default|oxlint>` flags to `bench/boat-run.sh` and `bench/run-all.mjs` (plus `--backend ts|rust`, `--squeal-dev <path>`, `--squeal-bin <path>`, `--profile <default|oxlint>` on `run-cell.mjs` / `session.mjs`).
     - In `bench/boat-run.sh`: in one `--no-env` boat.dev sandbox, transfer the pinned TS plugin (`--ref`, e.g. `ace84ed8f3` or `.`) AND (when `--rust` is given) a tracked source archive (`rust/`, `package.json`, `pnpm-lock.yaml`, schemas/assets needed by Cargo) so the sandbox builds BOTH release binaries with `cargo build --release --locked -j 2 -p squeal-daemon --features daemon-allocator --bin squeal-dev` and `cargo build --release --locked -j 2 -p squeal-cli --bin squeal`. Record distinct backend/SHA labels, binary SHA-256s, Rust/Cargo version, Node version, installed dep versions, and machine calibration. Reject version/protocol mismatch; fail cleanly before TTL with a partial-evidence marker if remaining sandbox time is insufficient for another pair.
     - Reject unsupported cells on the Rust backend explicitly (`age-store`, `churn`, `ff*`, `store-*`) with a clear error instead of silent TS fallback.
  2. **Explicit Oxlint 1.90.0 + code + coverage profile (`--profile oxlint`):**
     - `gen-project.mjs` installs pinned `oxlint: "1.90.0"` alongside `BENCH_DEPS` (`vitest`, `vite`, `@vitest/coverage-v8`), writes `.oxlintrc.json` (e.g. `no-debugger: "error"`) and `squeal.config.json` (`{"lint":{"enabled":true,"tools":["oxlint"],"include":["src/**"]}}`), keeping complexity and coverage enabled.
     - Preflight outside scored pushes proves a deterministic `.oxlintrc.json` (`debugger;`) lint failure and recovery on BOTH legs, rejecting silent disabled work.
     - Replace `Date.now()` edit content in `session.mjs` with deterministic nonzero root-specific values so both legs write identical bytes and record edit content hashes for comparison.
  3. **Fair measurement contract (`bench/lib.mjs`, `bench/run-cell.mjs`):**
     - Scoped process attribution by NUL `/proc/<pid>/cmdline`, executable/bundle, and exact worktree/common path pinned by `(pid, startTicks)`. Read `getconf PAGESIZE` and `getconf CLK_TCK` dynamically. Never kill processes by global regex.
     - Simultaneous `/proc/<pid>/smaps_rollup` `Pss` + `Rss` across the whole clone (daemon + hosts + lint + coverage mapper + store process, separating foreground CLI/hook trees), reporting both clone total and per-root (`total / worktrees`) peaks and idle averages.
     - Monotonic startup milestones (cold main & warm peer joins separately: spawn, ready, first publication/inventory, first current result, baseline settled, quiet), explicitly verifying **500/500 warm peer inheritance with 0 peer executions before edits** on `wt-3`/`wt-6`.
     - Post-Stop passive idle sampling on `wt-3` (and when `--post-stop-idle` is passed): keep session parents alive after Stop, sample `/proc` PSS/RSS, transient children, DB/WAL sizes (`store.sqlite`, `code.sqlite`, `lint.sqlite`), logical row counts, and passive writer stats at **+120 s and +420 s** after last Stop.
     - Offline `impact --json` runs AFTER `stop` on BOTH legs over independent consistent copies of the closed DBs in normal layout at identical canonical paths (excluding copy time), using real `squeal impact --json` (Rust release `squeal` vs TS `bin/squeal`), verifying IDs and output availability without touching live stores.
     - Correctness & SQLite integrity gate before crediting timings: verify per-root test keys/counts/revision, code files/counts/states, coverage manifests/parts, lint checks/states, expected break/fix hook push deliveries, and `PRAGMA integrity_check` + `PRAGMA foreign_key_check` on all three closed DBs.
  4. **Paired reporting (`bench/summarize.mjs`, `bench/compare.mjs`, `bench/trend.mjs`):**
     - Preserve all existing TS-vs-TS scoring and trend generation.
     - Support versioned paired Rust-vs-TS comparison: distinct backend+SHA labels, paired deltas on common metrics only (whole-clone & per-root PSS/RSS, cold/warm startup, first publication vs first result, hook/wait latencies, SQLite busy/holds, post-Stop +120/+420 s idle, offline `impact`), separate diagnostic counters, and raw error/failure preservation.
  5. **Unit tests in `test/bench/` (ZERO boat.dev or live bench execution in `032-320`!):**
     - Keep all existing `test/bench/*.test.ts` green on BOTH Node 26.13.0 and Node 22.19.0.
     - Add focused unit tests in `test/bench/` proving: alternating Rust-vs-TS scheduling & unsupported-cell rejection, `smaps_rollup` PSS/RSS + scoped `(pid, startTicks)` attribution, correctness/integrity gate rejecting disabled lint/missing coverage/stale results, and paired `summarize`/`compare`/`trend` output.
     - Run `pnpm run lint`, `pnpm run typecheck`, and `pnpm exec vitest run test/bench/` on BOTH Node 26.13.0 and Node 22.19.0.

---

## Sub-batch 10c-2b & 10c-2c (After `032-319` + `032-320` Land on `main` After Candidate CI & Review PASS)

- **`032-321` (boat.dev execution ONLY via `bench/boat-run.sh`):**
  1. Run paired Rust-vs-TS (`ace84ed8f3` / TS `0.1.812` vs landed Rust candidate) on boat.dev: `--cells ref,wt-3,wt-6 --steps 24 --repeat 3 --profile oxlint` (with code + coverage + Oxlint `1.90.0` + post-Stop +120/+420 s idle on `wt-3` + offline `impact` + 500/500 warm inheritance check).
  2. Run separate paired `size-l` pair on boat.dev (`--cells size-l --steps 24 --repeat 3 --profile oxlint`).
  3. Confirm carried Wave 10b notes on quiet boat.dev (`--release`): OpenCode Stop `waitMs=0` & `1500` latency breakdown (without loosening 500 ms) and 155,000-`w` native process proof.
  4. Fix and re-pair any real correctness or performance regression (>=15 points or healthy-limit breach).
- **`032-322` (Wave 10 closeout):**
  - Commit raw boat.dev results under `bench/results/`, regenerate `bench/results/TREND.md`, record full K1-K10 verdict, carried Wave 7/9.5d host proofs, 4-surface live e2e proof, paired boat.dev scorecard, and **Wave 11 unported CLI command list** in `status.md` and `docs/board/active/032-rust-core.md`, archive `032-319`..`032-322`, delete all `cand/032*` branches, and stop cleanly.

---

## R1 Repair (`reviews/wave-10c-2.md`, FAIL `50af73a273`, 6 blockers + S1)

Dispatched as 2 disjoint parallel Codex `gpt-6.3-astra` `high` workers:

### R1 Worker 1 (Rust `032-319`: B2 Rust half + B5 Rust half)
- **Owned files:**
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/bench.rs`
  - `rust/crates/squeal-daemon/src/registration/analysis/checkpoint.rs`
  - `rust/crates/squeal-daemon/src/writer/{queue.rs,transaction.rs,mod.rs}`
  - `rust/crates/squeal-daemon/src/service/output.rs`
  - `rust/crates/squeal-daemon/tests/service/bench.rs`
- **Fixes:**
  1. **B2 (Rust):** Add explicit `--fresh` flag to `squeal-dev bench-status` (sets `query.refresh = true` without `--wait`, establishing a fresh pinned owner cut and bracketing the scratch read with owner cuts so unchanged quiet roots return exit `0` with verified current D9 JSON/text while edited/unsettled roots still report stale/noncurrent). When `bench-status` (without `--wait`) cannot substantiate current D9 counts (`outcome != "settled"`), return an explicitly noncurrent/unavailable JSON (`available: false`, `reason: "stale"`) and text body instead of printing unqualified `available: true` / `all N test files current`! Add tests covering both renderings after 3s+ quiet AND after a real edit, with and without `--fresh`.
  2. **B5 (Rust):** Keep all-transaction diagnostics (`maxHoldUs`, `holdsOver250ms`, `recentHolds`, `committedChanges`) AND expose cumulative `BEGIN IMMEDIATE`-only write-hold counters (`writeMaxHoldUs`, `writeHoldsOver250ms`, including immediate no-op holds, excluding `BEGIN DEFERRED` reads) on `writer::Stats` and `service/output.rs`. Add unit/service tests proving a >250 ms deferred read increments `holdsOver250ms` with `writeHoldsOver250ms == 0`, while a >250 ms immediate write (including no-op) increments both.

### R1 Worker 2 (Bench `032-320`: B1, B2 bench half, B3, B4, B5 bench half, B6, S1)
- **Owned files:**
  - `bench/**` (excluding `bench/results/**`)
  - `test/bench/**`
- **Fixes:**
  1. **B1:** `bench/boat-pair.sh`: pass `--no-self-update` to `rustup toolchain install 1.100.1 --profile minimal --no-self-update`, keeping exact toolchain checks.
  2. **B2 (Bench):** `bench/bridge.mjs`: pass `--fresh` on Rust pathless `bench-status` calls (`!args.includes("--wait")`), charging refresh cost inside the timed status call, keeping exit `3` as failure in `checkSession` and preserving default 3000-8000 ms think times.
  3. **B3:** `bench/paired-sessions.mjs` & `bench/paired-report.mjs`: normalize TS selection objects and Rust path arrays; compute the exact expected unique test closure from the generated `GROUP = 25` module tree (or all `N` tests on `broad`) and expected edited Oxlint source file under `--profile oxlint`, check named request & revision, and reject partial, extra, unrelated, or duplicate entries. Add negative replay unit tests for BOTH TS and Rust (wrong file selection and duplicate broad test).
  4. **B4:** `bench/bridge.mjs` & `bench/paired-start.mjs`: remove `--settle-analysis` from `bridge.full()` so BOTH TS (`run --all --wait 600000`) and Rust (`bench-run --all --wait`) time the exact same test-only checkpoint in `runAll`, while BOTH legs separately time and require full analysis settlement in `settle(ctx, 0)`. Add unit test with delayed coverage after last test result.
  5. **B5 (Bench):** `bench/paired-report.mjs` & `bench/summarize.mjs`: read cumulative immediate-only `writeHoldsOver250ms` and `writeMaxHoldUs` for Rust `store.longWrites` comparison (keeping all-tx `holdsOver250ms`/`maxHoldUs` as separate diagnostics). Add unit test proving a 300 ms deferred read hold does not penalize `store.longWrites` or score while an immediate write hold does.
  6. **B6:** `bench/boat-run.sh`, `bench/boat-pair.sh`, `bench/run-all.mjs`: validate profiled cells before provisioning on BOTH TS-only and Rust-paired paths; give every profiled remote launch an outer `trap` exit recorder that always writes `PARTIAL` + `FINISHED` with exit code on failure; propagate nonzero exits and bound the SSH poll loop for both launch and `--attach`. Add unit tests for early rejection, summary failure, and missing-marker/bounded polling.
  7. **S1:** `bench/processes.mjs` & `bench/paired-start.mjs`: distinguish confirmed process exit (`ENOENT`/`ESRCH`) from unreadable `/proc` inspection on a still-live pinned child and mark that tick's clone total `null`/unknown rather than returning a partial sum. Add unit test.

---

## `032-321` First Boat.dev Paired Run (`ref@rust-r1` at `1ef4927412`) Performance & Correctness Repair

The first boat.dev paired run (`ref@ts-ace84ed8f3eb-r1` vs `ref@rust-1ef492741248-r1`, `--profile oxlint`, 500 files, AMD EPYC) proved huge wins (Rust idle PSS `39.6 MiB` vs TS `374.0 MiB`; `impact --json` `151 ms` / `11.3 MiB` vs TS `538 ms` / `149.2 MiB`; `startMain` `120 ms` vs `311 ms`; `0` SQLite busy waits or >250ms holds), and caught five concrete Rust daemon/engine bugs that failed `ref@rust-r1`:

### Worker (`032-321` Perf & Correctness Fix)
- **Owned files:**
  - `rust/crates/squeal-daemon/src/service/mod.rs`
  - `rust/crates/squeal-daemon/src/registration/**`
  - `rust/crates/squeal-daemon/src/writer/**`
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/**`
  - `rust/crates/squeal-engine/src/assembly/**`
  - `rust/crates/squeal-daemon/tests/service/**`
  - `rust/crates/squeal-daemon/tests/registration/**`
  - `rust/crates/squeal-daemon/tests/writer/**`
  - `rust/crates/squeal-engine/tests/assembly/**`
- **Five Root Causes to Fix:**
  1. **Dynamic host capacity slots (`squeal-daemon/src/service/mod.rs`):** Replace hardcoded `const SLOTS: usize = 2` with `default_host_slots()` matching TS `defaultHostSlots()` (`src/core/capacity/pool.ts:199` / `user-config.ts:35`): `std::thread::available_parallelism().map(usize::from).unwrap_or(2).saturating_sub(1).max(1)`. Pass that value to `Capacity::new` and report it in `stats()["capacity"]["limit"]`. (Previously `SLOTS = 2 < runner.tierSize (4)` caused `squeal-scheduler/src/width.rs:99` to truncate every 500-file `Kind::Batch` down to 4 files -> 125 tiny batches, 460.8 s `runAll` vs TS 52.9 s, `broad` 300 s timeout, and starved `LintPart::Backlog` into 574 commits.)
  2. **Host idle quiet timeout (`squeal-daemon/src/service/mod.rs`, `registration/drive.rs`, `tests/service/bench.rs`):** Separate consumer expiry (`CONSUMER_EXPIRY = Duration::from_secs(3)`) from engine host quiet retirement (`QUIET_AFTER = Duration::from_secs(120)`, matching TS `defaultHostIdleMinutes` 2-minute floor on <=16 GiB hosts, and respecting `runner.hostIdleMinutes` in `squeal.config.json` when set: `0` = never retire, `n > 0` = `n * 60 s`). Previously hardcoded `QUIET = 3s` killed the warm Vitest host during every 3-8 s agent think pause, causing every `pre-tool-use`, `post-tool-batch`, and `bench-status --fresh` to hit a `State::Quiet` cold Vitest restart (~3.5 s) and time out the 2 s hook budget (`2002-2009 ms`, `delivered: false`, missing all break/fix pushes). Keep `tests/service/bench.rs` fast (e.g., via a test-only `squeal-dev` flag or short `quiet_after` option on `serve`/`serve-inherited`, NOT a global 3 s default) so quiet-status tests do not sleep 120 s.
  3. **Warm local `Host::Js` reuse for `Kind::Batch` (`squeal-engine/src/assembly/run/launch.rs`, `drive.rs`):** For local `Host::Js(fast)`, do NOT spawn and tear down a brand-new cold Vitest process on every `Kind::Batch` when `lane.is_none()` (previously even a 1-file `bench-status --wait` spawned a 3.5 s cold Vitest process, making `benign` take `6.4 s` vs TS `0.4 s`, and `runAll` wasted ~437 s in cold restarts). Keep `owned` per-pass instances for `Host::Routed` (preserving `"batch"` and `"beside:vitest"` remote routing) AND for local `Host::Js` whenever `lane.is_some()` (`beside:vitest`, `slow:*`, `group:*`). Preserve concurrent edit handling during a local `Kind::Batch` without calling `self.hosts[part]` concurrently while it is running (e.g. allow `beside:vitest` on its own `owned` instance and/or an on-demand listing adapter only if an edit actually arrives mid-batch, never on the uncontested path).
  4. **Do not destroy healthy warm hosts on caller deadline expiry (`squeal-engine/src/assembly/confirm.rs`, `squeal-daemon/src/registration/drive/refresh.rs`):** When `poll_confirm_inputs(at, end)` hits the caller's own deadline (`Instant::now() >= end`) without observing producer movement or a non-timeout error, abandon confirmation (`self.abandon_confirmation()`) and return `Err(io::ErrorKind::TimedOut.into())` WITHOUT calling `withdraw_producers()` / `invalidate_hosts()` or setting `last_loss`, and in `refresh.rs` do NOT trigger `reconcile()` when `error.kind() == io::ErrorKind::TimedOut`. Keep `withdraw_producers()` strictly for actual producer movement (`!current || environment_moved || !check_project_nodes`) and genuine non-timeout errors.
  5. **Intentional stale-generation cancellation in `analysis::Lane` must not count as a writer failure (`squeal-daemon/src/registration/analysis/lane.rs`, `writer/mod.rs`, `writer/transaction.rs`, `writer/queue.rs`):** When `shared.generation != active` after `apply(tx)` inside `lane.rs`, roll back the stale write cleanly (zero rows committed, no `signal_commit`, no writer DB connection teardown) WITHOUT incrementing `stats.failures`. Preserve `Completion::RolledBack` + `stats.failures += 1` + connection drop for ALL real SQL errors, panics, `DatabaseBusy`, and `COMMIT` errors.
- **Required Tests (all targeted tests must pass on BOTH Node 26.13.0 and Node 22.19.0):**
  - Unit/engine test proving multiple sequential local `Host::Js` Vitest `Kind::Batch` runs reuse the warm host with ZERO extra Vitest spawns, while a concurrent edit mid-batch still preserves `beside:vitest` / cancellation semantics and `remote/routing/passes.rs` stays green.
  - Unit/engine test proving a caller timeout in `poll_confirm_inputs` returns `TimedOut` without invalidating/killing warm hosts or setting `last_loss`, whereas actual producer movement still withdraws producers.
  - Daemon writer/analysis test proving an intentional stale-generation rollback in `analysis::Lane` leaves zero partial rows AND `writers.code.failures == 0` (and `lint.failures == 0`), while a real SQL error still increments `failures == 1`.
  - Daemon service test proving `capacity.limit` scales with CPUs (`max(1, cpus - 1)`), `quiet_after` defaults to 120 s (respecting `runner.hostIdleMinutes`), and a session with 4-second think pauses keeps the host warm and delivers `post-tool-batch` break/fix pushes well under 2 s without timeouts.
- **Hard Guardrails:** Zero edits to TS `src/`, `plugins/*/dist/`, `bench/`, or `docs/board/**`; zero new top-level `tests/*.rs` binaries; zero live `~/.squeal` writes; NEVER run `bench/` locally; `cargo fmt --check`, `cargo clippy --locked --features squeal-daemon/daemon-allocator --all-targets -- -D warnings`, `cargo tree --locked -p squeal-cli` (no daemon/engine/code-pass/lint/openssl/tokio), and targeted Cargo tests on BOTH Node 26.13.0 and Node 22.19.0 (`-j 2`, `SQUEAL_REAL_HOSTS=1`).

### `032-321` Perf Repair R1 (Closing B1, B2, B3, S1 from `reviews/wave-10c-2-perf.md`)
- **Owned files:**
  - `rust/crates/squeal-engine/src/assembly/confirm.rs`
  - `rust/crates/squeal-engine/src/assembly/host/admission.rs`
  - `rust/crates/squeal-engine/tests/assembly/container/lifetime.rs`
  - `rust/crates/squeal-daemon/src/registration/drive.rs`
  - `rust/crates/squeal-daemon/src/registration/drive/refresh.rs`
  - `rust/crates/squeal-daemon/src/service/NOTES.md`
  - `rust/crates/squeal-daemon/tests/live/fixture.rs`
  - `rust/crates/squeal-daemon/tests/live/proof.rs`
  - `rust/crates/squeal-daemon/tests/registration/**`
  - `rust/crates/squeal-daemon/tests/service/**`
- **Required Fixes:**
  1. **B1 (`tests/live/fixture.rs` / `proof.rs`):** Give the disposable `linked_worktrees_survive_owner_loss` fixture an explicit short engine exit bound (`daemon.unusedExitMinutes: 0.05`) in its fixture config while preserving the competing `ensure` calls, process-exit assertion, and original 20 s timeout. Verify `live::proof::linked_worktrees_survive_owner_loss` passes on BOTH Node orders.
  2. **B2 (`confirm.rs`, `host/admission.rs`, `drive/refresh.rs`, `container/lifetime.rs`):** Separate producer outcomes at source (`Current`, `Changed`, `Error`, `TimedOut`/`Cancelled`). On both normal receive and `abandon_confirmation()` (including `refresh.rs:16-20`'s early caller timeout), consume any already-completed negative evidence (`Changed` or `Error`) for the matching inventory and call `withdraw_producers()` (recording genuine errors on `last_loss`), while still returning `TimedOut` to the expired caller and never treating a deadline-generated timeout as movement. Add regression tests for queued mismatch AND queued revocation/error with a delayed owner poll alongside the existing delayed-healthy case.
  3. **B3 (`registration/drive.rs` + unit/owner test):** Keep the host inactivity origin (`self.settled`) across no-op periodic 30 s watch reconciliations that do not advance revision or start real work; reset `self.settled = None` only on real activity (active runs, commands/edits/revision advances, active refresh, pending coverage, policy changes), while gating the actual `e.quiet()` call on safe readiness (`self.refresh.is_none() && c.ready && !c.running && !self.counters.coverage.pending` and `quiet()`'s runnable check) and preserving independent engine `idle_due`. Add an owner-loop test crossing multiple 30 s watch periods with an injected/testable clock proving `hostIdleMinutes: 1` and `null` (120 s) retire after no-op watch scans AND an edit restarts the inactivity bound.
  4. **S1 (`service/NOTES.md`):** Update lines 50-53, 111, 118 to match CPU-sized host slots, 3 s consumer expiry vs 120 s / `runner.hostIdleMinutes` host retirement, and the private `serve`/`serve-inherited` `--quiet-ms` test option.

### `032-321` Perf Repair R2 (Closing R2-B1 from `reviews/wave-10c-2-perf-r2.md`)
- **Owned files (strict — test fixtures ONLY, ZERO production code edits):**
  - `rust/crates/squeal-daemon/tests/live/fixture.rs`
  - `rust/crates/squeal-daemon/tests/live/proof.rs`
- **Required Fix (R2-B1):** Restore the original `CONFIG` in `tests/live/fixture.rs` (remove `"daemon":{"unusedExitMinutes":0.05}` from the shared `linked(tmp)` seed so `tests/hook_process/fixture.rs` keeps the default policy), and add a separate seed helper (e.g. `linked_with_config` or `linked_short_exit`) called ONLY from `tests/live/proof.rs::linked_worktrees_survive_owner_loss` before the seed commit. Keep all assertions in `proof.rs` and `hook_process` intact. Verify BOTH `hook_protocol -- live::proof::linked_worktrees_survive_owner_loss` AND the three `hook_process` tests (`history::arrival::lost_live_vote`, `history::arrival::private_to_peer_to_engine`, `history::idle::peer_trim_then_live_timeout`) pass on BOTH Node 26.13.0 and Node 22.19.0 pairings!

### `032-321` Perf Repair v2 (Boat.dev Run 2 Root-Caused Bottlenecks)

Run 2 (`a9be47bb40`) proved Run 1 fixes held (`writers.{main,code,lint}.failures == 0`, `busyAttempts == 0`, warm Vitest host stayed alive across the run), and isolated three remaining performance defects on 4-vCPU boat.dev (`ref` 500 files, `size-l` 2,000 files):

#### Worker 1 (`032-321-perf2-engine`): Engine & Daemon Fast Refresh, Post-Run Fence, Incremental/Pipelined Closures, and Wide Backlog/WidthTable
- **Owned files (strict, disjoint from Worker 2):**
  - `rust/crates/squeal-engine/src/assembly/**`
  - `rust/crates/squeal-engine/tests/**` (existing test binaries only; ZERO new top-level `tests/*.rs` binaries)
  - `rust/crates/squeal-daemon/src/registration/drive.rs`
  - `rust/crates/squeal-daemon/src/registration/drive/**`
  - `rust/crates/squeal-daemon/src/registration/analysis/checkpoint.rs`
  - `rust/crates/squeal-daemon/tests/service/**`
- **Required Changes:**
  1. **Pipelined, zero-sleep `Scan::poll` (`assembly/scan.rs`, `assembly/drive.rs`):** Pipeline a bounded window of `Host::Js` `closure` calls (e.g. up to 32 in flight while preserving deterministic closure ordering), drain all ready replies in one poll call, and return `Ok(now)` in `assembly/drive.rs` whenever `Scan::poll` made progress instead of sleeping 5 ms (`soon`) per file.
  2. **Fast-path unchanged `State::Ready` (`Fresh`/`Refresh`/`Checkpoint`, periodic watch scans, and post-tier completion):**
     - In `registration/drive.rs` + `drive/refresh.rs` + `assembly/confirm.rs`: when `e.control().ready && !e.control().quiet && !e.control().running && e.pending().is_none()`, confirm inputs (including `Config::read(&self.reg)?.same_settings(&self.config)` inside `compare()`) BEFORE calling `e.reconcile()`. If `Ok(Some(true))` (zero disk/producer/env/node/config drift), stay `State::Ready` and reply immediately with 0 `closure` IPC calls. If `Ok(Some(false))`, `compare()` already staged the changed pass; do NOT return `WouldBlock` for `Fresh`/`Refresh`/`Checkpoint` (only for `Confirm` / `flight_withdrawals`), instead wait for the normal `Discover -> Fence -> Key -> Publish -> Ready` cycle and reply once ready.
     - In `assembly/writer.rs`: on a no-op periodic watch scan (`!changed && !self.held() && self.state == State::Ready`), stay `State::Ready` unless `self.restart || self.withdraw_next || !self.invalidations.is_empty() || self.environment_moved()? || !self.check_project_nodes() || !Config::read(&self.reg)?.same_settings(&self.config)` (or a native producer drifted).
     - In `assembly/run/poll.rs` + `assembly/complete.rs`: when a tier finishes cleanly (`Ok(true)`, `self.state == State::Ready`, `!f.bar_all`, `f.barred.is_empty()`, `self.changed.is_empty()`, `self.invalidations.is_empty()`, `!self.restart`, `!self.withdraw_next`, `self.deferred.is_none()`, `self.pending().is_none()`), run `self.learn()?` first; if `learn()` did not invalidate and a full post-run fence (`producer_ready()`, `completion_moved(at)`, `Config::same_settings`, `environment_moved()`, `check_project_nodes()`, `full_pass(at)` with `!check.withdraws(&self.ledger)`) proves nothing moved during the tier, call `self.finish(at)` directly without re-running `State::Discover` or re-keying all test files. If anything moved, fall back to full `State::Dirty -> Discover -> Fence -> Key -> complete()`.
  3. **Incremental `Closure` cache on live `Host::Js` edits (`assembly/scan.rs`, `assembly/mod.rs`, `assembly/writer.rs`):** Cache per-part `(Vec<Environment>, HashMap<TestFileRef, Closure>)` on `WorktreeEngine` (cleared on host restart/retire/replace, `relist == Some(true)`, non-empty `recreated_projects`, changed `Environment`, `kit` external recheck, non-`Change::Change` or config/manifest edits, or empty `changes`). On an incremental edit, call `host.affected(&changed_paths)` and only re-fetch `host.closure(&file)` for test files that are absent from cache, in `affected.direct`/`affected.transitive`, whose cached `Closure.paths` contains a changed path or matches `file.path`, or that had incomplete closures or `globs`; reuse cached `Closure` for all untouched files. Preserve Kit K1-K10 soundness completely.
  4. **Vitest `WidthTable` + `Kind::Backlog` for `run --all` and broad (`>50`-file) waits (`assembly/plan.rs`, `assembly/groups.rs`, `registration/analysis/checkpoint.rs`):**
     - Parse `host.values().widths` (`projects` matching `f.project`: `ceiling` -> `w.max_workers`, `floor` -> `w.min_workers`) in `WorktreeEngine::work()`, matching `src/runners/vitest/width.ts`.
     - Add `WorktreeEngine::request_backlog(&mut self, files: &[TestFileRef]) -> io::Result<()>` to enqueue missing files in `Origin::Backlog` and wake the planner without creating a `Kind::Batch`.
     - In `checkpoint.rs`, when `q.files.is_empty()` (`bench-run --all`) or `counts.misses.len() > 50` (matching TS `SOURCE_PROMOTE_CAP = 50`), call `e.request_backlog(&counts.misses)?` instead of `e.request(...)` so 4-vCPU hosts (`Capacity(limit = 3)`) run wide `Kind::Backlog` batches (up to `backlog_size` = 200) instead of falling back to 4-file `Unleased` tiers.

#### Worker 2 (`032-321-perf2-code-pass`): Bounded `squeal-code-pass` SQLite `publish()` Hold on 4,000-File `size-l`
- **Owned files (strict, disjoint from Worker 1):**
  - `rust/crates/squeal-code-pass/src/**`
  - `rust/crates/squeal-code-pass/tests/**` (existing test binaries only; ZERO new top-level `tests/*.rs` binaries)
  - `rust/crates/squeal-daemon/src/registration/analysis/code.rs` (only the `pass::Batch` / `crap::Batch` write-loop call site)
- **Required Changes:**
  1. Eliminate the `254.3 ms` (`40,006` changes) SQLite `code` writer hold observed on `size-l` (`2,000` source + `2,000` test = `4,000` files):
     - Use `prepare_cached` across `squeal-code-pass/src/store/` hot loops (`states.rs`, `history.rs`, `counts.rs`, `parts.rs`, `mod.rs`, file queries).
     - Stage `self.files` in bounded chunks (instead of writing 4,000 un-staged `put_file` rows inside `publish()`) and move `clear_stage(&key)` out of `publish()` into bounded post-publish cleanup writer jobs (called by `code.rs`, while `commit()`/`apply()` keep standalone cleanup; `stage(0)` already clears any leftover staging rows so crash safety is preserved).
     - Optimize `adopt_states` / `adopt_transitions` (e.g. fast-path `UPDATE ... SET worktree_id = ? WHERE worktree_id = ?` when `w` has no existing rows, or bounded adoption without redundant deletes in the same transaction) and check `crap::Batch::publish()` on 2,000+ files so neither `pass` nor `crap` exceeds 250 ms.
  2. Add a 4,000-file (`size-l`-scale) regression test in `squeal-code-pass` verifying exact functional equivalence and asserting that `publish()` and every individual stage/cleanup transaction hold stays well under 250 ms (target < 100 ms).

### `032-321` Perf Repair v2 R1 (Closing B1-B4 and S1 from `reviews/wave-10c-2-perf2.md`)

#### R1 Worker A (`032-321-perf2-r1-engine`): B1, B2, B3, and S1
- **Owned files (strict, disjoint from R1 Worker B):**
  - `rust/crates/squeal-engine/src/assembly/**`
  - `rust/crates/squeal-engine/tests/**` (existing binaries only)
  - `rust/crates/squeal-scheduler/src/**`
  - `rust/crates/squeal-scheduler/tests/**` (existing binaries only)
  - `rust/crates/squeal-daemon/src/registration/drive.rs`
  - `rust/crates/squeal-daemon/src/registration/drive/**`
  - `rust/crates/squeal-daemon/src/registration/analysis/checkpoint.rs`
  - `rust/crates/squeal-daemon/tests/service/**`
- **Required Fixes:**
  1. **B1 (Stale coverage key after provider failure):** Require a clean terminal report (`End::Completed`, not `Crashed`/`TimedOut`/`Cancelled`/`Lost`) before taking the direct completion fence in `assembly/complete.rs` / `run/poll.rs`. Force rediscovery on adapter failure or recreation and honor adapter-side drift (`recheck` / invalidated cache) before reusing the inventory. Add a real Vitest regression test (coverage enabled, `observe.runtimeInputs: false`, moving external copy of provider after ready) proving the second request cannot publish under the old key while clean completions remain at 0 closure calls.
  2. **B2 (Permanent backlog starvation at `Capacity(1)`):** When the permanent host limit (`Capacity.limit` / `Grant.full_width`) cannot satisfy a multi-file `isolate: false` floor (e.g. `limit = 1 < floor = 2` on 1-2 CPU hosts), offer a single file with a 1-slot lease in `squeal-scheduler` (`width.rs` / `capacity`) without treating temporary contention (`full_width >= least`) as permanent. Cover both `wide_all` and `wide_named` at limits 1 and 3, keeping explicit caps and wide first tiers at 3.
  3. **B3 (Pipelined closure timeouts despite steady progress):** Preserve the hung-head `budget` timeout without charging queued closures for predecessors (track head-of-line stall time bounded by `budget` with sufficient wire deadline for the bounded window, and/or adaptively reduce the window down to serial on timeout). Test both steady slow progress (32 closures exceeding one `budget` in aggregate) and a truly stalled head timing out at `budget`.
  4. **S1 (`tests/service/boundary/presentation.rs`):** Update `same_revision_republication_does_not_confirm_a_pi_seed` to force an actual equal-revision publication via `Handle::evidence`, verify the stamp changed, and retain the refusal assertion (matching `published::idle_failure`), keeping no-op refresh covered separately. Verify `squeal-daemon --lib -- same_revision_republication_does_not_confirm_a_pi_seed clean_registered_head_skips_open_checks_without_claiming_a_run --ignored` passes on both Nodes!

#### R1 Worker B (`032-321-perf2-r1-code-pass`): B4
- **Owned files (strict, disjoint from R1 Worker A):**
  - `rust/crates/squeal-code-pass/src/**`
  - `rust/crates/squeal-code-pass/tests/**` (existing binaries only)
  - `rust/crates/squeal-daemon/src/registration/analysis/code.rs`
- **Required Fix:**
  1. **B4 (Cleanup failure loses committed pass retry):** Acknowledge successful publication (`pass.ack(&batch)`) and retain all retry obligations (`Read::Moved` retry set and `retry_at`) BEFORE any cleanup job runs in both standalone `squeal-code-pass` (`pass/mod.rs`, `pass/stage.rs`) and daemon `registration/analysis/code.rs`. Distinguish a cleanup failure from a failed publication so an interrupted cleanup or replacement generation between `publish` and `cleanup` never loses `Read::Moved` / `Read::Failed` retries or scheduled wakes. Add both regression tests (interrupted standalone cleanup with same-revision retry, plus daemon replacement between publish and cleanup) and verify release `size_l` holds remain well under 250 ms.

### `032-321` Perf Repair v3 (Boat.dev Run 3 Remaining Hook Latency, Broad-Edit Catch-Up, `bench-status` Exit-3, and `main` Inventory Hold)

Run 3 (`99283d8fc2`) beat TS on `ref` (`score 87 vs 82`, `0` long writes vs `2`, `-52%` idle PSS, `-85%` startup), proved `500/500` warm peer inheritance (`0` executions) on `wt-3`, achieved `0` `code`/`lint` holds over 250 ms on 4,000-file `size-l` (`code` max `122.7 ms`, `lint` max `25.6 ms`), and matched TS `keysHash` bit-for-bit on `size-l`. Three remaining issues blocked `wt-3` and `size-l`:

#### Worker 1 (`032-321-perf3-engine-hooks`): Hook Latency, Broad-Edit Catch-Up (011-25), and `bench-status --fresh` Exit-3
- **Owned files (strict, disjoint from Worker 2):**
  - `rust/crates/squeal-engine/src/assembly/plan.rs`
  - `rust/crates/squeal-engine/src/assembly/groups.rs`
  - `rust/crates/squeal-engine/src/assembly/confirm.rs`
  - `rust/crates/squeal-engine/src/listing/**`
  - `rust/crates/squeal-engine/tests/**` (existing binaries only)
  - `rust/crates/squeal-daemon/src/hook_read/**`
  - `rust/crates/squeal-daemon/src/service/hooks/drive/**`
  - `rust/crates/squeal-daemon/src/registration/analysis/checkpoint.rs`
  - `rust/crates/squeal-daemon/src/bin/squeal_dev/bench.rs`
  - `rust/crates/squeal-daemon/tests/service/**`
- **Required Changes:**
  1. **`bench-status --fresh` exit 3 during background analysis (`squeal_dev/bench.rs`):** For non-`--wait` `bench-status` (`!opt.query.wait`), do not set `query.analysis = true` (keep `query.analysis = false` unless `--settle-analysis` is passed on `bench-run --all`), so background `code`/`coverage` work across 3-6 worktrees never causes `bench-status --fresh` to exit 3 (`stale`) while the owner is live and ready and tests are current. Keep exit 3 when the owner is quiet/unready. Add regression coverage in `tests/service/bench.rs`.
  2. **Broad-edit catch-up demotion (`011-25`, `assembly/plan.rs`, `assembly/groups.rs`, `checkpoint.rs`):** Match TS `src/core/scheduler/edit-cut.ts` + `refinement.ts:412-420`: when an edit re-keys a wide set of test files (e.g. `src/core.ts` -> 500 or 2,000 files), keep directly edited test files, namesakes of changed sources, and up to `tier_size` shortest remaining affected files as `Origin::Edit`, and enqueue the rest as `Origin::EditCatchUp` (so they run as wide `Kind::Backlog` 200-file tiers instead of 500 four-file `Kind::Edit` tiers). In `WorktreeEngine::request_backlog`, release catch-up (`self.scheduler.release_catch_up(None)`) so broad waits wake catch-up batches immediately.
  3. **Cut hook `pre-tool-use`/`post-tool-batch`/`stop` latency (`hook_read/**`, `service/hooks/drive/**`, `listing/**`):**
     - Eliminate redundant duplicate `guard.recheck()` / `full_pass()` calls within a single hook invocation (`observe_with` + `peek.rs` / `ordinary.rs` currently run 3 `full_pass()` + 4 `durable::mark()` calls per tool hook, and `fast.rs` `Precheck -> News -> Decide` runs up to 9 `full_pass()` calls per Stop hook!) while preserving the exact final `Command::Confirm` + `durable::mark()` + SQL guard before any reply or write.
     - Optimize `Listing::observe` / `listing/git.rs` / `inspect.rs` (e.g. avoid redundant `git ls-files` subprocesses when `.git/index` stat and `HEAD` and status are unchanged, and eliminate per-file overhead in `full_pass()`) and `durable::scan` (avoid redundant JSON parsing of all 500-2,000 closures when only a mark or non-closure check is needed) so `pre-tool-use`/`post-tool-batch` drop well below 150 ms and `stop` stays well below 400 ms even on 2,000-file `size-l` and `wt-3`/`wt-6`.

#### Worker 2 (`032-321-perf3-main-writer`): Bounded `writers.main` Inventory Write Hold (< 150 ms on 2,000-File `size-l`)
- **Owned files (strict, disjoint from Worker 1):**
  - `rust/crates/squeal-daemon/src/inventory/**`
  - `rust/crates/squeal-daemon/src/journal/**`
- **Required Changes:**
  1. Eliminate the `265.6 ms` (`55,983` changes) `writers.main` inventory hold observed on 2,000-file `size-l` (`inventory/mod.rs`, `inventory/shared.rs`, `journal/**`):
     - Reuse transaction-scoped prepared statements for EVERY SQL statement executed inside loops (no `tx.execute` / `tx.prepare` inside per-file loops).
     - Skip redundant `DELETE` + re-`INSERT` churn for files whose key/walks/package views are unchanged, and skip unnecessary `DELETE` statements on fresh inserts where no prior row exists.
     - Keep 100% atomicity, schema compatibility, and exact functional equivalence.
  2. Add a 2,000-file (`size-l`-scale) release-mode test in `inventory/tests.rs` verifying exact functional equivalence and measuring both cold and incremental inventory publish holds well below 250 ms (target < 120 ms).

### Perf Repair v3 R1 (`reviews/wave-10c-2-perf3.md` FAIL at `2b34651e51`)

Close all 3 review findings (`B1`, `B2`, `S1`) cleanly with zero unrelated changes:

- **B1 (`hook_read` guard order on same-revision key withdrawal):**
  - Ownership: `rust/crates/squeal-daemon/src/hook_read/{guard.rs,owner/mod.rs,owner/durable.rs}` + `rust/crates/squeal-daemon/tests/hook_read/**`.
  - Restore the test-news check BEFORE the inventory mark (once in the same transaction) in both `hook_read/guard.rs:60-71` and `hook_read/owner/mod.rs:270-280` so a legitimately withdrawn key (`test_file_keys.key = NULL` without advancing revision) returns `Ok(false)` (movement / `Stale`) rather than `Err(InvalidQuery)` (`durable.rs:70-77`).
  - Keep deadline, identity, live-handle checks, and effect-boundary full-pass counts (`2/2/3`, 0 `git ls-files`) intact. Never turn arbitrary SQL errors into movement.
  - Verify `store_and_engine hook_read::fresh_failure_and_withdrawal` passes on BOTH Node pairings and pin all four guard outcomes (`tests`, `owner`, `facts`, `peek`) to `Ok(false)` after key withdrawal.
- **B2 (`assembly` edit-cut runner direct vs transitive reach, matching `011 C4 step 4` + TS `edit-select.ts:94-108` / `edit-cut.ts`):**
  - Ownership: `rust/crates/squeal-engine/src/assembly/{groups.rs,plan.rs,mod.rs,affected.rs}` (and any direct sibling files in `squeal-engine/src/assembly/` needed to thread runner direct/transitive reach cleanly), `rust/crates/squeal-engine/tests/assembly/**`, and `rust/crates/squeal-daemon/tests/service/wide.rs`.
  - Carry runner direct vs transitive reach into `enqueue_edits`:
    1. Always keep directly edited/named test files (`self.changed`) outside the budget.
    2. For each changed non-test source held by a closure, keep its reached namesakes; for a bare source (no reached namesake), keep its direct importers outside the budget (matching `selectEditWork` + `fetchEditCut`).
    3. Spend each runner part's `tierSize` short-file budget on remaining direct importers (shortest last-known duration first, unknown last), then on remaining transitive/reading files (shortest first).
    4. When runner reach is unavailable, keep edit work as `Origin::Edit` (do not demote blind).
    5. Demote remaining reached transitive files beyond the budget to `Origin::EditCatchUp` (still woken immediately on `request_backlog`).
  - Add a red-to-green regression test covering the exact 5-file no-wait case from `reviews/wave-10c-2-perf3.md` (`n.mjs` -> `mid.mjs` -> `a..d.test.mjs` transitive + `z.test.mjs` sole direct importer failing on edit: `z.test.mjs` runs at time 0 without waiting 120 s).
  - Update `rust/crates/squeal-daemon/tests/service/wide.rs` so the broad fixture uses actual transitive fanout (e.g., `core.mjs` -> `mid-*.mjs` -> `t-*.test.mjs`, matching `bench/gen-project.mjs`) or a reached namesake so both `wide_all` and `wide_named` still prove immediate wide backlog dispatch without depending on wrong direct-importer demotion.
- **S1 (`inventory::tests::size_l` release-only gate):**
  - Ownership: `rust/crates/squeal-daemon/src/inventory/tests.rs`.
  - Guard `fn size_l()` with `#[cfg(not(debug_assertions))]` so `cargo test -p squeal-daemon --lib -- --ignored` in debug CI does not run the release-only 150 ms timing assertion (`503 ms` under parallel debug CI), while `cargo test --release -p squeal-daemon --lib inventory::tests::size_l -- --ignored --nocapture` still enforces the exact `< 150 ms` bound unchanged. Keep `inventory_replay_is_quiet_and_exact` (`scale::exercise(16)`) running in debug mode with zero Clippy `dead_code` warnings.

### Perf Repair v3 R2 (`reviews/wave-10c-2-perf3-r2.md` FAIL at `5281b678ae` — single blocker `R2-B2`)

- **R2-B2 (`assembly/edit.rs` dual declared + runtime-observed reader parity with `edit-cut.ts:110-125`):**
  - Ownership: `rust/crates/squeal-engine/src/keying/**` (minimal read-only accessor for per-file observed path membership), `rust/crates/squeal-engine/src/assembly/edit.rs`, and `rust/crates/squeal-engine/tests/assembly/discovery/edit.rs`.
  - Expose per-file observed path membership from `Keying` to `assembly/edit.rs`. For a held changed path, count a runtime-observed read in `cut.readers` even when the same path is also in `key.declared` (matching `src/core/scheduler/edit-cut.ts:110-125` `heldBeyondInputs`). Keep it in budgeted readers (never bare direct fallback), and do NOT restore an unconditional small-edit shortcut.
  - Add a red-to-green no-wait regression test in `tests/assembly/discovery/edit.rs` with both a declared-and-runtime-read file (`inputs: ["data.txt"]`, `observe: { runtimeInputs: true }`, reads `data.txt`) AND a separate declared-only control (`inputs: ["data.txt"]`, does NOT read `data.txt`): require the observed reader's failure at scheduler time 0 while the declared-only control remains in `Origin::EditCatchUp`.

### Perf Repair v4 (`032-321`: Astra Priority 1 Proof-Preserving SQLite Hook & Snapshot Optimization)

Authorized by human (2026-12-17 17:26 CET) from Astra verification report (`@2277.77`) while Run 4 paired boat.dev benchmarks complete in the background. **Do NOT weaken any safety fence, do NOT change the `2/2/3` hook pass contract, and do NOT change tests-first withdrawal guard ordering.**

- **Ownership (STRICT):**
  - `rust/crates/squeal-daemon/src/writer/database.rs`
  - `rust/crates/squeal-daemon/src/test_news/**`
  - `rust/crates/squeal-daemon/src/results/history.rs` (read-side consolidation helpers shared with `test_news` only; zero write-side/schema changes)
  - `rust/crates/squeal-daemon/src/hook_read/**`
  - Tests in `rust/crates/squeal-daemon/tests/hook_read/**`, `rust/crates/squeal-daemon/tests/service/fast/**`, `rust/crates/squeal-daemon/src/writer/**`, `rust/crates/squeal-daemon/src/test_news/**`
  - ZERO edits to TS `src/`, `plugins/*/dist/`, `Cargo.toml`/`Cargo.lock`, schema SQL, or any file outside ownership. ZERO new top-level `tests/*.rs` binaries.

- **Required Optimizations (100% proof-preserving, baseline -> after measured on boat.dev):**
  1. **Cache ONLY the immutable expected reference schema fingerprint per `StoreKind` (`writer/database.rs:44-53`):**
     - Compute the in-memory `SCHEMA` reference fingerprint once per process per `StoreKind` (`OnceLock` / static array) instead of opening an in-memory SQLite DB and executing `schema.sql` on every `writer::snapshot` / `Database::new`.
     - Continue opening the actual scratch store read-only (`SQLITE_OPEN_NOFOLLOW`), starting a transaction, and validating live pragmas + live `sqlite_schema` fingerprint on every snapshot. Never cache actual database validity.
  2. **Eliminate N+1 witness point queries & duplicate `results::load` scans inside `test_news` (`test_news/proof.rs`, `results/history.rs`):**
     - Replace the per-file `SELECT key,value FROM meta WHERE key=?` loop + separate `results::load(tx, wt)` re-scan with a single indexed prefix/range scan of `meta` for `wt`'s witness keys (`dev.results.[<wt>,...`) paired with the ordered `test_file_keys` scan, decoding/verifying each witness once in the same transaction while preserving exact digest byte order (`Budget` hashing), row/file bounds (`FILES`/`CHECKS`), missing/orphan/malformed witness rejection (`Error::InvalidQuery`), and witness-count parity.
     - Keep `results::load(tx, wt)` intact for all other callers (sharing the clean prefix-scan helper).
  3. **Specialize `test_news::Guard::revalidate` and avoid redundant work (`test_news/mod.rs:70-110`, `test_news/rows.rs`, `test_news/proof.rs`, `hook_read/project.rs`):**
     - Preserve exact byte-for-byte `Guard` digest equivalence with `read(tx, &self.pin, 0, None)` (including `QueryReturnedNoRows` -> `Ok(false)`, invalid witness -> `Err(InvalidQuery)`, failing-check `witnessed_frame` budget charges, and tests-first withdrawal ordering in `hook_read/guard.rs` & `hook_read/owner/mod.rs`), while eliminating unnecessary allocations/presentation building (`view`, `states`, `ids`, `producers`, `history_keys`) during guard-only revalidation.
     - Preserve raw closure-byte proof in `hook_read/owner/durable.rs`; avoid decoding closures or rebuilding equivalent indexes when the caller does not need them.
  4. **Verification & timing proof:**
     - Add parity tests asserting `Guard::revalidate` produces the exact same outcome (`Ok(true)`, `Ok(false)`, `Err(InvalidQuery)`) as full `read()` across: clean state, changed check/state, withdrawn key (`key=NULL`), removed/replaced pin, missing/corrupt/extra witness, and failing-check frame attribution.
     - Measure before-vs-after isolated release timings on a disposable boat.dev sandbox at 500-file and 2,000-file scale (`writer::snapshot`, `test_news::read`, `Guard::revalidate`, and `unchanged_hook_passes` 2/2/3 intact), and verify full targeted Cargo gates on BOTH Node `26.13.0` and `22.19.0` pairings. Do NOT run `bench/` (paired Run 5 starts ONLY after Run 4 completes and Perf-v4 lands).

### Perf Repair v5 (`032-321`: Astra Priority 2 Proof-Preserving Disk Comparison & `full_pass()` Optimization)

Authorized by human (2026-12-17 20:41 CET) while Run 5 `ref,wt-3` (`bench-w10-main-v5`) finishes in the background. Run 5 `size-l` (2,000 tests / 4,000+ files) proved Perf-v4 eliminated long `writers.main` holds (`max 82.7 ms`, `0` holds > 250 ms) and brought `hook.sessionStart` inside the 750 ms healthy limit (`691 ms`), while hook confirmations still hit the 2,000 ms cap on 4,000+ files (`pre-tool-use` 584 ms med / 950 ms p95, `post-tool-batch` 1,094 ms med / 1,910 ms p95 / 2,013 ms max, `stop` 2,007 ms). **Do NOT weaken any safety fence, do NOT change the `2/2/3` hook pass contract, and do NOT skip fresh disk verification.**

- **Ownership (STRICT):**
  - `rust/crates/squeal-engine/src/listing/**`
  - `rust/crates/squeal-engine/src/revision/**`
  - `rust/crates/squeal-engine/src/install/**`
  - `rust/crates/squeal-engine/src/assembly/confirm.rs`
  - `rust/crates/squeal-engine/src/assembly/quiet.rs`
  - `rust/crates/squeal-engine/src/assembly/writer.rs`
  - `rust/crates/squeal-engine/src/assembly/executable.rs`
  - `rust/crates/squeal-engine/src/assembly/host/admission.rs`
  - `rust/crates/squeal-watch/src/native.rs` (minimal read-only `Watch::needs_rearm(&self) -> bool` accessor, coordinator-authorized during execution after baseline showed `spec` + `watch.update` = 17.0 ms/pass)
  - Tests in `rust/crates/squeal-engine/tests/**` (existing binaries only) and `rust/crates/squeal-daemon/tests/service/fast/**` (existing binary only)
  - ZERO edits to TS `src/`, `plugins/*/dist/`, `Cargo.toml`/`Cargo.lock`, `squeal-keys`, `squeal-daemon/src/`, or any file outside ownership. ZERO new top-level `tests/*.rs` binaries.

- **Required Work (measure first, optimize strictly proof-preserving, verify before/after on boat.dev):**
  1. **Measure per-phase `--release` spans FIRST on boat.dev (500-file and 2,000-file / 4,000-total-file fixture with realistic `node_modules`):**
     - Break down `WorktreeEngine::confirm_inputs()` / `compare()` + `full_pass()` wall time into: `producers_current`, `environment_moved` (`Config::read` vs `installed_dependencies`), `check_project_nodes`, `listing.membership` (`git status` + index stat), `listing.select`, `root.inspect` loop, `git::mark_ignored`, `listing.spec`, `ledger.stage` (`Disk::stat` + hashing), `observe_views`, `watch.update`, and `index.impact`.
     - Report exact baseline vs after per-phase medians (and 500-file + 2,000-file end-to-end `Before`/`Post`/`Stop` hook medians) from the SAME boat.dev VM.
  2. **Eliminate redundant per-file syscalls and re-work inside `Listing::observe` + `Ledger::stage` (100% proof-preserving):**
     - **Single `statat` per file across `listing/inspect.rs` and `revision/mod.rs`:** `Root::inspect` already calls `statat(dir, part, SYMLINK_NOFOLLOW)` on every file and discards all stat fields except hard-link `st_ino`, and then `Disk::stat` re-walks every ancestor and calls `statat(..., SYMLINK_NOFOLLOW)` a second time on all 4,000 files. Carry the live `FileStat` observed during `Listing::observe` directly into `Ledger::stage` as the initial `before` stat for unchanged verified non-racy regular files and leaf symlinks. Whenever a file is changed, unverified (restored), racy (`< 2000 ms`), or negative `ctime`, `observe` MUST still execute the full 3-attempt `Disk::hash` + `Disk::stat` moving-read verification loop.
     - **Eliminate O(depth * N) repeated ancestor `openat` + `.git` `statat` + `close` in `listing/inspect.rs`:** Group or traverse selected paths by parent directory so each ancestor directory is opened once with `NOFOLLOW` and checked for nested `.git` once per directory (with end-of-directory identity verification against ancestor replacement/TOCTOU, matching `listing/views.rs` safety, never reusing fds across passes or accepting a swapped ancestor or nested checkout).
     - **Cache validated `PathId` membership on accepted `git::Membership` (`listing/git.rs`, `listing/mod.rs`):** When `self.membership` is reused unchanged (0 `git ls-files`), avoid re-parsing all raw NUL-delimited bytes, re-running `validate()`, re-interning 4,000 paths via `ledger.intern()`, and rebuilding a fresh `BTreeMap` on every pass. Invalidate cleanly on membership refresh or registration/ledger change.
     - **Reuse the pinned `Root` fd in `observe_views` (`listing/views.rs`) and optimize any other dominant phase revealed by step 1** (e.g., `environment_moved` / `DiskInstall`, `listing.spec` / unchanged `watch.update` while strictly preserving rearm-after-loss).
  3. **Strict correctness invariants (must add/keep adversarial tests for every one):**
     - Restored-mtime / 2-second racy window / 3-attempt moving-read `WouldBlock` rejection.
     - Ancestor directory replaced by symlink or swapped mid-pass (`Entry::Outside` / `WouldBlock`), nested `.git` directory rejection, leaf symlink hash (`readlinkat`), hard-link `rules.links` tracking, FIFO/non-regular file (`Entry::Other`) handling, ignored-file extra inputs (`check-ignore --no-index`), and watch rearm after backend loss.
     - `unchanged_hook_passes` stays at exact `2/2/3` full passes with `0` `git ls-files`.
  4. **Verification:**
     - Run full targeted Cargo gates on BOTH Node `26.13.0` and `22.19.0` pairings on boat.dev (`fmt`, `tree` 0 forbidden, debug + release `clippy -D warnings`, `squeal-engine` `--test listing --test assembly --test outcomes --test paths -- --include-ignored`, `squeal-daemon` `--test daemon_service --test store_and_engine -- --include-ignored --skip kit:: --skip launch::process::real_scope_`, `--lib -- --include-ignored ::fast::`), plus `lint`, `typecheck`, `git diff --check`. Do NOT run `bench/` (paired Run 6 starts ONLY after `bench-w10-main-v5` completes AND Perf-v5 lands). Delete the boat.dev sandbox and confirm deletion before finishing.

### Perf Repair v5 R1 (`reviews/wave-10c-2-perf5.md` FAIL at `78ffc6f7a3` — close B1 and B2 cleanly)

Close both review blockers (`B1`, `B2`) with zero unrelated edits while preserving the full Perf-v5 latency win (`full_pass` ~11.5 ms at 500 tests / ~30 ms at 2,000 tests) and exact `2/2/3` hook pass contract:

- **Ownership (STRICT):**
  - `rust/crates/squeal-engine/src/listing/{mod.rs,inspect.rs,git.rs,NOTES.md}`
  - `rust/crates/squeal-engine/src/revision/disk.rs`
  - Tests in `rust/crates/squeal-engine/tests/listing/**` and `rust/crates/squeal-engine/tests/assembly/**` (existing binaries only; ZERO new top-level `tests/*.rs` binaries)
  - ZERO edits to TS `src/`, `plugins/*/dist/`, `Cargo.toml`/`Cargo.lock`, `squeal-keys`, `squeal-daemon/src/`, `squeal-watch/`, or any file outside ownership.
- **Required Fixes:**
  1. **B1 (Stale leaf stat across external `git check-ignore` wait — `listing/mod.rs`, `listing/git.rs`):**
     - Never reuse a leaf `FileStat` (or hard-link rule) captured *before* an external `git check-ignore --no-index` subprocess completes.
     - Arrange the ignore check strictly BEFORE `Root::open` + `Walk` leaf inspection (or refresh leaf evidence after any non-empty ignore check — running `check-ignore` BEFORE `Walk` is strongly preferred if it preserves single-stat reuse when `check-ignore` runs AND avoids holding any `Walk` FDs across the `git` subprocess, while checking exact `Entry::Outside`/`hold_temp` equivalence).
     - Add both regression tests from `reviews/wave-10c-2-perf5.md`:
       1. Real `assembly` `Scratch` `node:test` test (`n.mjs=1` settled mtime, `inputs: ["missing.txt"]`, armed Git wrapper overwriting `n.mjs=2` during `check-ignore`): assert `confirm_inputs` returns `false`, `status().files[0].current` is `false`, and `pending_pass_changed()` is `true` without any intervening watch drain.
       2. `tests/listing` test (`abc` -> `xyz` written during `check-ignore`): assert 1 change, 1 update, and accepted hash for `xyz`.
  2. **B2 (Unbounded directory FDs under low `ulimit -n 256` — `listing/inspect.rs`, `listing/mod.rs`, `revision/disk.rs`):**
     - Hard-cap live `Walk` directory descriptors to a small bound (e.g. `<= 16` open FDs) enforced **before every `descend()` open**, spilling evicted/closed entries to `self.closed` (`HashMap<PathBuf, Stat>`, 0 FDs) for end-of-pass verification — even while descending a 70-deep path!
     - Spill/close ALL `Walk` directory descriptors into `self.closed` BEFORE any external wait (`check-ignore`) and BEFORE `Ledger::stage` (`Disk`) runs (preserving full end-of-pass `walk.verify(&root)` + `root.verify(&self.repo.root)`!).
     - In `Disk::listed` (`revision/disk.rs`), stream no-follow parent descent holding at most 2 FDs (current + next) instead of accumulating a full `Vec<OwnedFd>` stack (keeping ordinary `Disk::new` symlink-following walk intact!).
     - Add low-FD (`RLIMIT_NOFILE = 256` child-process) regression tests in `tests/listing/comparison.rs` covering BOTH shapes from `reviews/wave-10c-2-perf5.md`:
       1. 125 sibling dirs (`a0/f`..`a124/f`) + 70-deep `z/sub/.../item` at revision 0.
       2. Two concurrent shallow `Listing` passes (126 one-level dirs each, first paused 300 ms in `check-ignore`).
     - Keep all evicted-group ancestor-swap/symlink/nested-`.git` rejection tests passing!
  3. **Verification:**
     - Confirm both B1 & B2 tests fail before the fix (or verify red->green cleanly), verify `--release` isolated timings on boat.dev still retain the Perf-v5 `full_pass` win (including with `check-ignore` and wide trees), and pass the targeted Cargo matrix on BOTH Node `26.13.0` and `22.19.0` pairings (`fmt`, `tree`, debug+release `clippy -D warnings`, `squeal-engine` lib/listing/assembly/outcomes/paths/revision/revision_disk, `squeal-watch`, `squeal-daemon` `daemon_service` + `store_and_engine` + `--lib ::fast::`, `lint`, `typecheck`, `git diff --check`). Delete the boat.dev sandbox and confirm deletion before settling!

### Perf Repair v5 R2 (`reviews/wave-10c-2-perf5-r2.md` FAIL at `730dae8b46` — single blocker `R2-B1`)

- **Ownership (STRICT):**
  - `rust/crates/squeal-engine/src/listing/{inspect.rs,mod.rs}`
  - `rust/crates/squeal-engine/tests/listing/comparison.rs`
  - ZERO edits to any other file.
- **Required Fix (`R2-B1`):**
  - Record the `PathId`s omitted for `Entry::Outside` during preflight (`Walk::ignore_input`), without storing any leaf stats.
  - In the post-`check-ignore` loop (`listing/mod.rs`), if a non-held `Scope::CheckIgnore` path was omitted as `Entry::Outside` in preflight and now observes any non-`Entry::Outside` entry, return `Err(io::ErrorKind::WouldBlock)` before staging so the next observation retries cleanly with fresh `git status` + `check-ignore`.
  - Do NOT query through symlinks, call `hold_temp` twice, or add a second Git wait after collecting leaf evidence.
  - Add the exact regression test from `reviews/wave-10c-2-perf5-r2.md` (`inner/file` in `.gitignore`, tracked sibling `inner/foo`, absent exact extras `inner/file` + `missing`, `git init -q inner`, `check-ignore` wrapper moves `inner/.git` and writes `xyz > inner/file`): assert first pass returns `WouldBlock` (no wrong revision) and retry produces one `ignored: true` addition for `inner/file`.
  - Verify red -> green locally/boat on BOTH Node pairings (`squeal-engine --test listing --test assembly -- --include-ignored`, `squeal-daemon --lib -- --include-ignored unchanged_hook_passes`, `cargo fmt --check`, `cargo clippy --workspace --all-targets --features squeal-daemon/daemon-allocator -- -D warnings`, `git diff --check`). Delete any boat sandbox before settling.
